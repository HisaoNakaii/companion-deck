const { chromium } = require("playwright-core"),
  http = require("http"),
  fs = require("fs"),
  path = require("path"),
  assert = require("assert");
const root = path.resolve("dist");
const server = http.createServer((req, res) => {
  let f = path.join(root, req.url === "/" ? "index.html" : req.url);
  if (!f.startsWith(root + path.sep) || !fs.existsSync(f))
    return res.writeHead(404).end();
  res.setHeader(
    "Content-Type",
    {
      ".js": "text/javascript",
      ".html": "text/html",
      ".css": "text/css",
      ".woff2": "font/woff2",
    }[path.extname(f)] || "application/octet-stream",
  );
  res.end(fs.readFileSync(f));
});
server.listen(0, "127.0.0.1", async () => {
  let b;
  try {
    b = await chromium.launch({ channel: "msedge", headless: true });
    let p = await b.newPage({ hasTouch: true });
    p.setDefaultTimeout(8000);
    p.on("pageerror", console.error);
    await p.addInitScript(() => {
      window.isTauri = true;
      window.results = [];
      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "main" } },
        transformCallback: () => 0,
        invoke: async (cmd, data) => {
          if (cmd === "config") return { last: "localhost" };
          if (cmd === "status") return { name: "Test Host", pointer: true };
          if (cmd === "pointer") window.results.push(...data.frames);
          if (cmd === "action") window.results.push(data.data.keys);
        },
      };
    });
    await p.goto("http://127.0.0.1:" + server.address().port);
    await p.getByRole("button", { name: "Client", exact: true }).tap();
    await p.waitForSelector(".linked");
    await p.waitForSelector("#launch", { state: "detached" });
    const c = await p.context().newCDPSession(p),
      touch = async (type, ...points) =>
        c.send("Input.dispatchTouchEvent", {
          type: "touch" + type,
          touchPoints: points.map(([id, x, y]) => ({ id, x, y })),
        });
    const pos = async (sel, id) => {
      let r = await p.locator(sel).first().boundingBox();
      return [id, r.x + r.width / 2, r.y + r.height / 2];
    };
    let left = await pos(".mousekey", 1),
      pad = await pos(".track", 2);
    await touch("Start", left);
    await p.waitForTimeout(1150);
    await touch("Start", left, pad);
    pad[1] += 40;
    await touch("Move", left, pad);
    await touch("End");
    let finger = [1, pad[1] - 130, pad[2]];
    await touch("Start", finger, pad);
    pad[2] += 60;
    finger[2] += 60;
    await touch("Move", finger, pad);
    await touch("End");
    let shift = await pos("[aria-label=Shift]", 1),
      a = await pos("[aria-label=A]", 2);
    await touch("Start", shift);
    await touch("Start", shift, a);
    await touch("End");
    await p.locator("[aria-label=B]").tap();
    let bk = await pos("[aria-label=Backspace]", 1);
    await touch("Start", bk);
    await p.waitForTimeout(630);
    await touch("End");
    await p.waitForTimeout(120);
    let out = await p.evaluate(() => window.results);
    console.log(out);
    assert(out.filter((a) => a[3] === 1).length >= 3);
    assert(out.some((a) => a[0] > 0 && a[3] === 1));
    assert(out.some((a) => a[2] > 0));
    assert(out.some((a) => a[3] === 0));
    assert(out.includes("Shift+a") && out.includes("b"));
    assert(out.filter((a) => a === "Backspace").length >= 3);
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
