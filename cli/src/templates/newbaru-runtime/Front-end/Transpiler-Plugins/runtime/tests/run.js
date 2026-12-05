const { execFileSync } = require("child_process");
const path = require("path");
let failed = false;
for (const f of ["contract.test.js"]) {
  try { process.stdout.write(execFileSync(process.execPath, [path.join(__dirname, f)], { encoding: "utf8" })); }
  catch (e) { failed = true; process.stdout.write((e.stdout || "") + (e.stderr || "")); }
}
process.exit(failed ? 1 : 0);
