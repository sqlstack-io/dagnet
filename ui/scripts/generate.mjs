import { execFileSync } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import openapiTS, { astToString } from "openapi-typescript";

const destination = new URL("../packages/dagnet-ui/src/schema.d.ts", import.meta.url);
const executable = process.env.DAGNET_FIXTURE_HOST ?? "fixture-host";
const document = execFileSync(executable, ["--openapi"], {
  encoding: "utf8",
  maxBuffer: 16 * 1024 * 1024,
});
const contract = JSON.parse(document);
// Shared views consume response models. Each host owns the routes and session headers.
contract.paths = {};
const command = "npm run generate";
const source = "fixture-host --openapi";
const generated = `// Generated from ${source}. Run ${command}; do not edit.\n`
  + astToString(await openapiTS(contract));
if (process.argv.includes("--check")) {
  if (await readFile(destination, "utf8") !== generated) {
    throw new Error(`Control types are stale; rebuild ${executable} and run ${command}.`);
  }
  console.log("Control client matches the native OpenAPI contract.");
} else {
  await writeFile(destination, generated);
  console.log("Control client generated from the native OpenAPI contract.");
}
