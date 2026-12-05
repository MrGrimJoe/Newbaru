#!/usr/bin/env node
const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

// `docs` is handled entirely by this npm wrapper, not the Rust binary. See
// newbaru-docs.js: the guides ship inside this package (npm/docs/).
if (process.argv[2] === "docs") {
  const { run } = require("./newbaru-docs.js");
  run(process.argv.slice(3)).then((code) => process.exit(code));
  return;
}

const binName = process.platform === "win32" ? "nbaru.exe" : "nbaru";
const binPath = path.join(__dirname, "..", "dist", binName);

if (!fs.existsSync(binPath)) {
  console.error(
    "\nnewbaru: the nbaru binary isn't installed. This usually means " +
      "postinstall didn't run or failed -- try reinstalling with " +
      "`npm install -g newbaru` and check the output above for an error.\n"
  );
  process.exit(1);
}

const result = spawnSync(binPath, process.argv.slice(2), { stdio: "inherit" });

if (result.error) {
  console.error(`\nnewbaru: failed to run nbaru: ${result.error.message}\n`);
  process.exit(1);
}

process.exit(result.status === null ? 1 : result.status);
