/**
 * `bun run test` and `bun run test:model` side by side: vitest is mostly
 * waiting on its workers and tear on its host process, so together they
 * take about as long as the slower one. Each one's output is printed whole
 * once it finishes, so replay lines (PBT_REPLAY=…, `replay: tear test …`)
 * stay intact for CI's summary. Fails if either fails.
 */
import { spawn } from 'node:child_process'

function run(script: string): Promise<number> {
  return new Promise((resolve) => {
    const child = spawn('bun', ['run', script], {
      stdio: ['ignore', 'pipe', 'pipe'],
    })
    const out: Array<Buffer> = []
    child.stdout.on('data', (chunk: Buffer) => out.push(chunk))
    child.stderr.on('data', (chunk: Buffer) => out.push(chunk))
    child.on('close', (code) => {
      process.stdout.write(
        `\n── bun run ${script} (exit ${code}) ──\n${Buffer.concat(out).toString()}`,
      )
      resolve(code ?? 1)
    })
  })
}

const codes = await Promise.all(['test', 'test:model'].map(run))
process.exit(codes.some((code) => code !== 0) ? 1 : 0)
