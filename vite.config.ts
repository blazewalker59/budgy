import { defineConfig } from 'vitest/config'
import tsconfigPaths from 'vite-tsconfig-paths'
import { tanstackStart } from '@tanstack/react-start/plugin/vite'
import viteReact from '@vitejs/plugin-react'
import tailwindcss from '@tailwindcss/vite'
import { cloudflare } from '@cloudflare/vite-plugin'

const isTest = process.env.VITEST === 'true'

const config = defineConfig({
  define: {
    // Surfaced by `GET /health` as `version`. CI builds carry the deploying
    // commit; local builds report nothing.
    __BUDGY_VERSION__: JSON.stringify(process.env.GITHUB_SHA ?? ''),
  },
  // CI reads no size report; computing every chunk's gzip size costs time.
  build: { reportCompressedSize: false },
  test: {
    globals: true,
    environment: 'node',
    // Node tests share one module graph per worker (no vi.mock of ours
    // there, and each builds its own database), which saves re-importing
    // Drizzle and the app for every file. Component tests stub the server
    // functions, so each keeps its own graph.
    projects: [
      {
        extends: true,
        test: {
          name: 'node',
          include: ['src/__tests__/**/*.test.{ts,tsx}'],
          exclude: ['src/__tests__/components/**', '**/*.dom.test.tsx'],
          isolate: false,
        },
      },
      {
        extends: true,
        test: {
          name: 'dom',
          include: [
            'src/__tests__/components/**/*.test.tsx',
            'src/__tests__/**/*.dom.test.tsx',
          ],
        },
      },
    ],
  },
  plugins: [
    tsconfigPaths(),
    // Cloudflare plugin conflicts with Vitest (sets resolve.external for SSR).
    !isTest && cloudflare({ viteEnvironment: { name: 'ssr' } }),
    tailwindcss(),
    tanstackStart(),
    viteReact(),
  ],
})

export default config
