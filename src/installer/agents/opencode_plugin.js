// @sentinel-plugin: the installer only replaces or removes a file with this line.
// Sentinel: forwards opencode events to the local daemon and answers permissions
// with the decision taken there. Written by `sentinel install`; `sentinel
// uninstall` removes it. Without a daemon it does nothing, and it never logs.

import { readFileSync } from "node:fs"
import { request } from "node:http"
import { homedir } from "node:os"
import { join } from "node:path"

const ROUTE = "/v1/agents/opencode/event"
const DEFAULT_PORT = 7777
const EVENT_TIMEOUT_MS = 2000
const RETRY_MS = 1000

// Test-only injection point for the port-owner table. It is never read from
// configuration or environment variables; production uses /proc/net/tcp.
let procNetTcp = "/proc/net/tcp"
export function __setProcNetTcpForTests(path) {
  procNetTcp = String(path)
}

// Only a LISTEN on 127.0.0.1:<port> owned by this process's effective uid may
// receive the token; any failure to read the table is treated as not owned.
function ownsPort(port) {
  try {
    const table = readFileSync(procNetTcp, "utf8")
    const status = readFileSync("/proc/self/status", "utf8")
    const match = status.match(/^Uid:\s+\d+\s+(\d+)/m)
    if (!match) return false
    const uid = Number(match[1])
    const want = `0100007F:${Number(port).toString(16).toUpperCase().padStart(4, "0")}`
    for (const line of table.split("\n")) {
      const cols = line.trim().split(/\s+/)
      if (cols.length < 8) continue
      if (cols[1].toUpperCase() !== want || cols[3].toUpperCase() !== "0A") continue
      if (Number(cols[7]) === uid) return true
    }
    return false
  } catch {
    return false
  }
}

// The config directory and port, read on every send.
function endpoint() {
  const dir = join(process.env.XDG_CONFIG_HOME || join(homedir(), ".config"), "sentinel")
  let port = DEFAULT_PORT
  try {
    port = JSON.parse(readFileSync(join(dir, "config.json"), "utf8")).port ?? DEFAULT_PORT
  } catch {}
  return { dir, port }
}

// Start time of this process (field 22 of its stat), which the daemon re-reads.
function startTime() {
  try {
    const stat = readFileSync("/proc/self/stat", "utf8")
    return Number(stat.slice(stat.lastIndexOf(")") + 2).split(" ")[19])
  } catch {
    return undefined
  }
}

// The answer of the daemon, or null when there is none for any reason.
// `timeout` 0 waits as long as the daemon holds the request.
function post(envelope, timeout) {
  return new Promise((resolve) => {
    try {
      const { dir, port } = endpoint()
      if (!ownsPort(port)) {
        resolve(null)
        return
      }
      // Read on every send and never kept: the token may be rotated, and must not leak.
      const token = readFileSync(join(dir, "token"), "utf8").trim()
      const body = JSON.stringify(envelope)
      const req = request(
        {
          host: "127.0.0.1",
          port,
          path: ROUTE,
          method: "POST",
          timeout,
          headers: {
            authorization: `Bearer ${token}`,
            "content-type": "application/json",
            "content-length": Buffer.byteLength(body),
          },
        },
        (res) => {
          let text = ""
          res.setEncoding("utf8")
          res.on("data", (chunk) => (text += chunk))
          res.on("error", () => resolve(null))
          res.on("end", () => {
            try {
              resolve(JSON.parse(text))
            } catch {
              resolve(null)
            }
          })
        },
      )
      req.on("timeout", () => req.destroy())
      req.on("error", () => resolve(null))
      req.on("close", () => resolve(null))
      req.end(body)
    } catch {
      resolve(null)
    }
  })
}

// Plugin calls answer with the value itself or with `{ data: value }`.
const unwrap = (result) => result?.data ?? result

export default {
  id: "sentinel",
  setup(ctx) {
    // The same file is also offered to contexts without the server calls.
    if (typeof ctx?.event?.subscribe !== "function" || typeof ctx?.session?.get !== "function") {
      return
    }
    const controller = new AbortController()
    const starttime = startTime()
    const texts = new Map() // last text of each session's running turn
    const sessions = new Set() // where to look for pending permissions
    const asking = new Set() // permission ids with a request open at the daemon

    const envelope = async (event, sessionID) => {
      let directory = event.location?.directory
      try {
        const session = unwrap(await ctx.session.get({ sessionID }))
        directory = session?.location?.directory ?? directory
      } catch {}
      return { event, directory, agent_pid: process.pid, agent_starttime: starttime }
    }

    // Every instance gets every event, but only the instance of the session's
    // directory sees the request and can answer it.
    const owns = async (sessionID, id) => {
      try {
        const pending = unwrap(await ctx.permission.list({ sessionID })) ?? []
        return pending.some((request) => request.id === id)
      } catch {
        const session = unwrap(await ctx.session.get({ sessionID }))
        return session?.location?.directory === ctx.location?.directory
      }
    }

    // The decision did not reach opencode: the daemon logs why and, if the
    // request is still open, shows it again to be answered in the terminal.
    const report = async (event, decision, error) => {
      const { id, sessionID } = event.data
      let pending = false
      try {
        pending = await owns(sessionID, id)
      } catch {}
      const body = await envelope(event, sessionID)
      body.event = {
        type: "sentinel.reply_failed",
        data: { ...event.data, decision, pending, error: String(error?.message ?? error) },
      }
      await post(body, EVENT_TIMEOUT_MS)
    }

    const ask = async (event) => {
      const { id, sessionID } = event.data
      if (asking.has(id)) return
      asking.add(id)
      try {
        if (!(await owns(sessionID, id))) return
        const answer = await post(await envelope(event, sessionID), 0)
        const decision = answer?.decision
        if (!decision) return
        try {
          await ctx.permission.reply({ sessionID, requestID: id, decision })
        } catch (error) {
          await report(event, decision, error)
        }
      } catch {
        // Nothing to tell: opencode keeps asking in the terminal.
      } finally {
        asking.delete(id)
      }
    }

    const forward = async (event) => {
      const type = event?.type ?? ""
      const data = event?.data ?? {}
      const sessionID = data.sessionID ?? data.form?.sessionID
      if (type === "session.text.ended") {
        texts.set(sessionID, data.text)
        return
      }
      if (!/^(permission|form|session\.execution)\./.test(type)) return
      if (sessionID) sessions.add(sessionID)
      if (type === "permission.asked") {
        ask(event) // open until decided: the events behind it must not wait
        return
      }
      if (type === "session.execution.started") texts.delete(sessionID)
      const body = await envelope(event, sessionID)
      body.text = texts.get(sessionID)
      await post(body, EVENT_TIMEOUT_MS)
    }

    // What was asked while the stream was away.
    const relist = async () => {
      for (const sessionID of sessions) {
        try {
          const pending = unwrap(await ctx.permission.list({ sessionID }))
          for (const data of pending ?? []) {
            ask({ type: "permission.asked", data: { ...data, sessionID } })
          }
        } catch {}
      }
    }

    const listen = async () => {
      let first = true
      while (!controller.signal.aborted) {
        try {
          const stream = ctx.event.subscribe({ signal: controller.signal })
          if (!first) await relist()
          first = false
          for await (const event of stream) {
            await forward(event).catch(() => {})
          }
        } catch {}
        await new Promise((resolve) => setTimeout(resolve, RETRY_MS))
      }
    }
    listen()
    return () => controller.abort()
  },
}
