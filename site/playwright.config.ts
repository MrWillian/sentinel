import { defineConfig, devices } from '@playwright/test';

// The tests run against the built site, served as static files under its base.
const url = 'http://127.0.0.1:4329/sentinel/';

export default defineConfig({
  testDir: 'tests/e2e',
  forbidOnly: !!process.env.CI,
  reporter: 'list',
  use: { ...devices['Desktop Chrome'], baseURL: url, locale: 'pt-BR' },
  webServer: {
    // `--ignore-lock` keeps the server in the foreground: run by a coding agent, Astro 7 would
    // otherwise detach it, and Playwright would see it exit.
    command: 'npm run preview -- --port 4329 --host 127.0.0.1 --ignore-lock',
    url,
    reuseExistingServer: false,
  },
});
