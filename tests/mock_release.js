// A stand-in for GitHub's "latest release" answer, for tests/update.sh. usage: node mock_release.js PORT TAG ASSET MODE   (MODE: digest | baddigest | none | sums)
const http = require("http"), crypto = require("crypto");
const [port, tag, asset, mode] = [Number(process.argv[2]), process.argv[3], process.argv[4], process.argv[5] || "digest"];
const bytes = Buffer.concat([Buffer.from("#!/bin/sh\necho updated program\n"), crypto.randomBytes(4096)]);
const hex = crypto.createHash("sha256").update(bytes).digest("hex");
http.createServer((req, res) => {
  const base = `http://127.0.0.1:${port}`;
  if (req.url === "/latest") {
    const a = { name: asset, browser_download_url: `${base}/dl/${asset}`, size: bytes.length };
    if (mode === "digest") a.digest = "sha256:" + hex; if (mode === "baddigest") a.digest = "sha256:" + "0".repeat(64);
    const assets = [a]; if (mode === "sums") assets.push({ name: "SHA256SUMS", browser_download_url: `${base}/dl/SHA256SUMS`, size: 100 });
    res.setHeader("Content-Type", "application/json"); res.end(JSON.stringify({ tag_name: tag, body: "## What's new\n- test release", html_url: base + "/release", assets }));
  } else if (req.url === `/dl/${asset}`) res.end(bytes);
  else if (req.url === "/dl/SHA256SUMS") res.end(`${hex}  ${asset}\n`);
  else { res.statusCode = 404; res.end("no"); }
}).listen(port, "127.0.0.1", () => console.log("mock up " + hex));
