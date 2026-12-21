const params = new URLSearchParams(self.location.search)
const scriptName = params.get("script") || "./samsara.js"

try {
  const samsaraModule = await import(scriptName)
  const wasmName = scriptName.replace(".js", "_bg.wasm")

  await samsaraModule.default(wasmName)
} catch (e) {
  console.error("worker failed to initialize:", e)
  throw e
}
