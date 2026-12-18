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
      window.axes = [0, -1];
      Object.defineProperty(navigator, "getGamepads", {
        value: () => [
          {
            id: "Deck",
            index: 0,
            mapping: "standard",
            axes: window.axes,
            buttons: [],
            connected: true,
          },
        ],
      });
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

    const axes = async (x, y) =>
      p.evaluate(
        (a) => {
          window.axes = a;
        },
        [x, y],
      );
    const drain = () => p.evaluate(() => window.results.splice(0));
    await p.waitForTimeout(350);
    assert((await drain()).every((f) => !f[0] && !f[1]));
    await axes(0, 0);
    await p.waitForTimeout(400);
    await axes(1, -0.1);
    await p.waitForTimeout(150);
    let horizontal = await drain();
    assert(horizontal.some((f) => f[0] > 0) && horizontal.every((f) => !f[1]));
    await touch("Start", pad);
    await axes(0, -1);
    pad[1] += 40;
    await touch("Move", pad);
    await touch("End");
    await p.waitForTimeout(3450);
    let drag = await drain();
    assert(drag.every((f) => !f[1]) && drag.some((f) => f[0] >= 130));
    assert(drag.filter((f) => f.every((v) => v === 0)).length >= 3);
    await p.locator("[aria-label=Settings]").click();
    assert.equal(await p.getByLabel("Trackpad speed").getAttribute("max"), "8");
    assert.equal(
      await p.getByLabel("Stick speed", { exact: true }).getAttribute("max"),
      "5",
    );
    await p.getByLabel("Joystick mouse").uncheck();
    await p.keyboard.press("Escape");
    await axes(0, 0);
    await p.waitForTimeout(400);
    await axes(0, -1);
    await p.waitForTimeout(200);
    assert((await drain()).every((f) => !f[1]));
    console.log(
      "Passed Mouse mode drift, touch priority, idle heartbeat and settings",
    );
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
