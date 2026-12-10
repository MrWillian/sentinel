#!/bin/sh
# What becomes public when the repository does: secrets in every ref (PROD-41), personal data
# (PROD-42), PR and issue texts (PROD-44) and product-strategy documents (PROD-45).
# Needs docker, git, gh and python3 on the host. Rewrites nothing.
#   dev/audit-publicacao.sh [REPORT.md]   (default: a new temp directory)
# The report holds personal data, so a path inside any git work tree is refused (PROD-46).
#   dev/audit-publicacao.sh --selftest
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
exec python3 -I - "$ROOT" "$@" <<'EOF'
import json, os, random, re, socket, string, subprocess, sys, tempfile
from pathlib import Path

GITLEAKS = "ghcr.io/gitleaks/gitleaks:v8.28.0"
HOME_PATH = re.compile(r"/home/[A-Za-z0-9._-]+")
EMAIL = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}")
STRATEGY = re.compile(
    r"\b(?:modelo de neg[óo]cio|business model|planos? pagos?|paid plans?|pre[çc]os?|prices?|"
    r"pricing|concorrentes?|concorr[êe]ncia|competitors?|competidor(?:es)?|monetiza\w*|"
    r"assinaturas? (?:mensal|anual)|freemium|mercado|receita|revenue|"
    r"clientes? pagantes?|open source ou produto)\b",
    re.IGNORECASE,
)


def run(*cmd, **kw):
    return subprocess.run(cmd, check=True, capture_output=True, text=True, **kw).stdout


def gitleaks(mount, *args):
    """Runs gitleaks over `mount` and returns its findings with the secret redacted."""
    with tempfile.TemporaryDirectory() as out:
        subprocess.run(
            ["docker", "run", "--rm", "-u", f"{os.getuid()}:{os.getgid()}",
             "-e", "GIT_CONFIG_COUNT=1", "-e", "GIT_CONFIG_KEY_0=safe.directory",
             "-e", "GIT_CONFIG_VALUE_0=*",
             "-v", f"{mount}:/scan:ro", "-v", f"{out}:/out", GITLEAKS, *args,
             "--redact=100", "--exit-code", "0", "--no-banner", "--log-level", "error",
             "--report-format", "json", "--report-path", "/out/r.json", "/scan"],
            check=True,
        )
        return json.loads(Path(out, "r.json").read_text() or "[]")


def mirror(repo, tmp):
    """Every local ref of `repo`, plus the branches and PR heads GitHub still serves."""
    dest = Path(tmp, "mirror.git")
    run("git", "clone", "--quiet", "--mirror", "--no-hardlinks", str(repo), str(dest))
    git = ("git", "-C", str(dest))
    subprocess.run([*git, "update-ref", "-d", "refs/stash"], capture_output=True)
    url = subprocess.run(["git", "-C", str(repo), "remote", "get-url", "origin"],
                         capture_output=True, text=True).stdout.strip()
    fetched = False
    if url:
        fetched = subprocess.run(
            [*git, "fetch", "--quiet", url,
             "+refs/heads/*:refs/github/heads/*", "+refs/pull/*/head:refs/github/pull/*"],
            capture_output=True).returncode == 0
    return dest, url, fetched


def api(path):
    # --slurp wraps the pages in one array.
    pages = json.loads(run("gh", "api", "--paginate", "--slurp", path))
    return [item for page in pages for item in page]


def github_texts(repo):
    """(label, text) for every title, body and comment of PRs and issues."""
    base = "repos/{owner}/{repo}"
    os.chdir(repo)
    texts, pulls = [], []
    number = lambda url: url.rstrip("/").split("/")[-1]
    for item in api(f"{base}/issues?state=all&per_page=100"):
        kind = "PR" if "pull_request" in item else "issue"
        if kind == "PR":
            pulls.append(item["number"])
        texts.append((f"{kind} #{item['number']}", f"{item['title']}\n{item.get('body') or ''}"))
    for item in api(f"{base}/issues/comments?per_page=100"):
        texts.append((f"comentário em #{number(item['issue_url'])}", item.get("body") or ""))
    for item in api(f"{base}/pulls/comments?per_page=100"):
        texts.append((f"comentário de revisão em #{number(item['pull_request_url'])}",
                      f"{item.get('path', '')}\n{item.get('body') or ''}\n{item.get('diff_hunk') or ''}"))
    for n in pulls:
        for item in api(f"{base}/pulls/{n}/reviews?per_page=100"):
            if item.get("body"):
                texts.append((f"revisão em #{n}", item["body"]))
    for item in api(f"{base}/comments?per_page=100"):
        texts.append((f"comentário no commit {item['commit_id'][:8]}", item.get("body") or ""))
    return texts


def personal(text, hosts):
    """(line, kind, value) of each home path, e-mail and machine name."""
    found = []
    for n, line in enumerate(text.splitlines(), 1):
        for kind, pattern in [("caminho", HOME_PATH), ("e-mail", EMAIL), *hosts]:
            for m in pattern.finditer(line):
                found.append((n, kind, m.group(0)))
    return found


def documents(repo):
    """Files under .specs/ and docs/, tracked or not yet ignored."""
    out = run("git", "-C", str(repo), "ls-files", "-z", "--cached", "--others",
              "--exclude-standard", "--", ".specs", "docs")
    return sorted(p for p in out.split("\0") if p and Path(repo, p).is_file())


def read_document(path):
    if path.suffix.lower() == ".pdf":
        r = subprocess.run(["pdftotext", str(path), "-"], capture_output=True, text=True)
        return r.stdout if r.returncode == 0 else None
    try:
        return path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return None


def inside_git(path):
    """True when `path` would land in a work tree or a git directory, ignored or not."""
    folder = next(p for p in path.parents if p.is_dir())
    return subprocess.run(["git", "-C", str(folder), "rev-parse", "--is-inside-work-tree"],
                          capture_output=True).returncode == 0


def audit(repo, report, hostnames):
    hosts = [("máquina", re.compile(rf"(?<![\w.-]){re.escape(h)}(?![\w-])")) for h in hostnames if h]
    out = ["# Varredura antes de abrir o repositório", ""]
    with tempfile.TemporaryDirectory() as tmp:
        bare, url, fetched = mirror(repo, tmp)
        refs = run("git", "-C", str(bare), "for-each-ref", "--format=%(refname)").split()
        commits = run("git", "-C", str(bare), "rev-list", "--all", "--count").strip()
        head = run("git", "-C", str(repo), "rev-parse", "HEAD").strip()
        branch = run("git", "-C", str(repo), "rev-parse", "--abbrev-ref", "HEAD").strip()
        dirty = len(run("git", "-C", str(repo), "status", "--porcelain").splitlines())
        out += [f"Origem: {url or '(sem origin)'}. {len(refs)} refs, {commits} commits.",
                "Branches e refs de PR do GitHub: " + ("incluídas." if fetched else "**NÃO buscadas**."),
                f"`.specs/` e `docs/` lidos na árvore de trabalho em {head} ({branch}), "
                f"{dirty} caminho(s) com mudança ou fora do git.",
                "As refs lidas, com o commit de cada uma, estão no fim.", ""]
        read_refs = run("git", "-C", str(bare), "for-each-ref",
                        "--format=%(objectname) %(refname)").splitlines()

        out += ["## Segredos no histórico (gitleaks, valor omitido)", ""]
        found = gitleaks(bare, "git", "--log-opts=--all")
        out += [f"- {f['RuleID']} | {f['File']}:{f['StartLine']} | commit {f['Commit'][:8]}"
                for f in found] or ["Nenhum."]

        texts = github_texts(repo)
        scan = Path(tmp, "texts")
        scan.mkdir()
        for i, (_, text) in enumerate(texts):
            Path(scan, f"{i}.txt").write_text(text, encoding="utf-8")
        out += ["", f"## Segredos em PRs, issues e comentários ({len(texts)} textos)", ""]
        out += [f"- {f['RuleID']} | {texts[int(Path(f['File']).stem)][0]}"
                for f in gitleaks(scan, "dir")] or ["Nenhum."]

    out += ["", "## Dados pessoais em PRs, issues e comentários", ""]
    out += [f"- {label}: {kind} `{value}`"
            for label, text in texts
            for kind, value in sorted({(k, v) for _, k, v in personal(text, hosts)})] or ["Nenhum."]

    rows, unread, strategy = [], [], []
    for name in documents(repo):
        text = read_document(Path(repo, name))
        if text is None:
            unread.append(name)
            continue
        rows += [f"- {name}:{n}: {kind} `{value}`" for n, kind, value in personal(text, hosts)]
        terms = sorted({m.group(0).lower() for m in STRATEGY.finditer(text)})
        if terms:
            strategy.append(f"- {name} ({', '.join(terms)})")
    out += ["", "## Dados pessoais em .specs/ e docs/", ""] + (rows or ["Nenhum."])
    out += ["", "## Documentos que citam modelo de negócio, preço, mercado ou concorrentes", ""]
    out += strategy or ["Nenhum."]
    out += ["", "## Arquivos que a varredura não lê (olhar à mão)", ""]
    out += [f"- {name}" for name in unread] or ["Nenhum."]

    out += ["", "## Autores e e-mails nos commits", ""]
    authors = run("git", "-C", str(repo), "log", "--all", "--format=%an <%ae>%n%cn <%ce>")
    out += [f"- {a}" for a in sorted(set(authors.splitlines()))]
    out += ["", "## Refs lidas", ""] + [f"- {r}" for r in read_refs]
    Path(report).write_text("\n".join(out) + "\n", encoding="utf-8")


def report_path(args):
    """The report of the argument, or `relatorio.md` in a new temporary directory."""
    return Path(args[0] if args else Path(tempfile.mkdtemp(prefix="sentinel-auditoria-"),
                                          "relatorio.md")).resolve()


def where(report):
    return f"relatório (fora do git, não o copie para o repositório): {report}"


def selftest(script):
    secret = "ghp_" + "".join(random.SystemRandom().choices(string.ascii_letters + string.digits, k=36))
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp, "repo")
        (repo / "docs").mkdir(parents=True)
        git = ["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@example.com",
               "-c", "commit.gpgsign=false"]
        run("git", "init", "--quiet", "-b", "main", str(repo))
        (repo / "docs/notas.md").write_text("limpo\nver /home/alice/x e alice@corp.dev em caixa-azul\n")
        (repo / "docs/plano.md").write_text("Modelo de negócio e concorrentes.\n")
        (repo / "docs/neutro.md").write_text("Como instalar. Precondition and precompile.\n")
        (repo / "docs/plan-en.md").write_text("Our business model, prices and competitors.\n")
        (repo / "docs/outro.md").write_text("Analisar a concorrência e o preço.\n")
        run(*git, "add", "-A")
        run(*git, "commit", "--quiet", "-m", "base")
        run(*git, "switch", "--quiet", "-c", "outra")
        (repo / "conf.env").write_text(f"GITHUB_TOKEN={secret}\n")
        run(*git, "add", "-A")
        run(*git, "commit", "--quiet", "-m", "segredo")
        sha = run(*git, "rev-parse", "HEAD").strip()
        # A branch that exists only as a remote-tracking ref: the clone of a repository whose
        # origin is gone still has to be read.
        remote_secret = "ghp_" + "".join(random.SystemRandom().choices(string.ascii_letters + string.digits, k=36))
        run(*git, "switch", "--quiet", "-c", "remota")
        (repo / "outro.env").write_text(f"GITHUB_TOKEN={remote_secret}\n")
        run(*git, "add", "-A")
        run(*git, "commit", "--quiet", "-m", "segredo remoto")
        remote_sha = run(*git, "rev-parse", "HEAD").strip()
        run(*git, "update-ref", "refs/remotes/origin/remota", remote_sha)
        run(*git, "switch", "--quiet", "main")
        run(*git, "branch", "--quiet", "-D", "remota")
        head = run(*git, "rev-parse", "HEAD").strip()

        stub = Path(tmp, "bin/gh")
        stub.parent.mkdir()
        replies = {
            "/issues?": [{"number": 7, "title": "PR", "body": f"token {secret}", "pull_request": {}}],
            "/issues/comments": [{"issue_url": "x/issues/9", "body": "em /home/bob"}],
            "/pulls/comments": [{"pull_request_url": "x/pulls/7", "body": "carol@corp.dev"}],
            "/reviews": [{"body": "rodei na caixa-azul"}],
            "/comments?": [],
        }
        stub.write_text(
            "#!/usr/bin/env python3\nimport json,sys\n"
            f"replies={replies!r}\n"
            "path=sys.argv[-1]\n"
            "key=next(k for k in ['/issues?','/issues/comments','/pulls/comments','/reviews','/comments?'] if k in path)\n"
            "print(json.dumps([replies[key]]))\n")
        stub.chmod(0o755)
        os.environ["PATH"] = f"{stub.parent}:{os.environ['PATH']}"
        report = Path(tmp, "r.md")
        audit(repo, report, ["caixa-azul"])
        text = report.read_text()

    def section(title):
        return text.split(f"## {title}")[1].split("\n## ")[0]

    failures = 0

    def check(name, ok):
        nonlocal failures
        failures += not ok
        print(("ok " if ok else "FALHOU ") + name)

    refused = []
    for inside in [Path(script).parents[1] / "relatorio-selftest.md",
                   Path(script).parents[1] / "target/relatorio-selftest.md"]:
        r = subprocess.run([script, str(inside)], capture_output=True, text=True, timeout=60)
        refused.append(r.returncode != 0 and "dentro de um repositório git" in r.stderr
                       and not inside.exists())
    history = section("Segredos no histórico")
    check("segredo em outra branch relatado sem o valor",
          "github-pat | conf.env:1 | commit " + sha[:8] in history and secret not in text)
    check("segredo so em ref remota relatado sem o valor",
          "github-pat | outro.env:1 | commit " + remote_sha[:8] in history
          and remote_secret not in text)
    docs = section("Dados pessoais em .specs/ e docs/")
    check("dados pessoais com arquivo e linha", all(
        f"- docs/notas.md:2: {x}" in docs
        for x in ["caminho `/home/alice`", "e-mail `alice@corp.dev`", "máquina `caixa-azul`"]))
    secrets_t = section("Segredos em PRs")
    data_t = section("Dados pessoais em PRs")
    check("textos de PRs e issues varridos",
          "github-pat | PR #7" in secrets_t
          and "comentário em #9: caminho `/home/bob`" in data_t
          and "comentário de revisão em #7: e-mail `carol@corp.dev`" in data_t
          and "revisão em #7: máquina `caixa-azul`" in data_t)
    strategy = section("Documentos que citam")
    check("documentos de estrategia listados",
          all(f"docs/{d}.md" in strategy for d in ["plano", "plan-en", "outro"])
          and "docs/neutro.md" not in strategy)
    check("relatorio dentro do git recusado", all(refused))
    first, second = report_path([]), report_path([])
    check("sem argumento grava num diretorio temporario novo, fora do git",
          first.parent != second.parent and first.parent.is_dir() and not first.exists()
          and not inside_git(first) and first.name == "relatorio.md"
          and str(first) in where(first))
    for d in (first.parent, second.parent):
        d.rmdir()
    check("commit e refs lidos registrados",
          f"na árvore de trabalho em {head} (main)" in text
          and f"- {sha} refs/heads/outra" in section("Refs lidas")
          and f"- {head} refs/heads/main" in section("Refs lidas"))
    if failures:
        print(text.replace(secret, "<segredo>"))
        sys.exit(1)


root, args = sys.argv[1], sys.argv[2:]
if args == ["--selftest"]:
    selftest(os.path.join(root, "dev/audit-publicacao.sh"))
elif len(args) <= 1 and not any(a.startswith("-") for a in args):
    report = report_path(args)
    if inside_git(report):
        sys.exit(f"{report} fica dentro de um repositório git; o relatório tem dados pessoais. "
                 "Escolha um caminho fora, ou rode sem argumento.")
    audit(Path(root), report, [socket.gethostname()])
    print(where(report))
else:
    sys.exit("uso: dev/audit-publicacao.sh [RELATORIO.md] | --selftest")
EOF
