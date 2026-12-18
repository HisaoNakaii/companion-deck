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
      Object.defineProperty(navigator, "getGamepads", { value: () => [] });
      window.results = [];
      window.reports = [];
      window.callbacks = [];
      window.emit = (pads) =>
        window.callbacks[window.handler]({
          payload: {
            pads,
            message: pads.length
              ? "SDL3 active"
              : "No Linux input devices visible",
          },
        });

      window.__TAURI_INTERNALS__ = {
        metadata: { currentWindow: { label: "main" } },
        transformCallback: (cb) => window.callbacks.push(cb) - 1,
        invoke: async (cmd, data) => {
          if (cmd === "plugin:event|listen" && data.event === "native-pads") {
            window.handler = data.handler;
            return 1;
          }
          if (cmd === "report") {
            window.reports.push(data.report);
            if (window.delayFirstReport) {
              window.delayFirstReport = false;
              await new Promise((r) => setTimeout(r, 180));
            }
          }
          if (cmd === "config") return { linux: true, last: "localhost" };
          if (cmd === "status")
            return {
              name: "Test Host",
              pointer: true,
              gamepad: true,
              audio: { volume: 75 },
              brightness: 80,
            };
          if (cmd === "pointer") window.results.push(...data.frames);
          if (cmd === "action") window.results.push(data.data.keys);
        },
      };
    });
    await p.goto("http://127.0.0.1:" + server.address().port);
    await p.getByRole("button", { name: "Client", exact: true }).tap();
    await p.waitForSelector(".linked");
    await p.waitForSelector("#launch", { state: "detached" });

    const send = async (x, a = 0) =>
      p.evaluate(
        ([x, a]) =>
          window.emit(
            x === null
              ? []
              : [
                  {
                    instance: 1,
                    name: "Steam Virtual Gamepad",
                    steam: true,
                    axes: [x, 0, 0, 0],
                    buttons: [a, ...Array(16).fill(0)],
                  },
                ],
          ),
        [x, a],
      );
    const forward = p.getByRole("button", { name: "Controller", exact: true });
    await send(null);
    await forward.click();
    await p.getByText(/No Linux input devices visible/).waitFor();
    await send(0, 1);
    await p.getByText("Buttons · A", { exact: true }).waitFor();
    assert.equal(
      await p
        .locator(".stick-details select")
        .first()
        .locator("option")
        .count(),
      2,
    );
    await p.keyboard.press("Escape");
    await send(0);
    await p.waitForTimeout(400);
    await send(1);
    await p.waitForFunction(() =>
      window.results.some((f) => f[0] > 0 && f[1] === 0),
    );
    await forward.click();
    await send(1, 1);
    await p.waitForFunction(() =>
      window.reports.some((r) => r[1] === 16 && r[4] === 255 && r[5] === 127),
    );
    await send(null);
    await p.waitForFunction(() => window.reports.some((r) => !r.length));
    assert.equal(
      await p
        .getByRole("button", { name: "Mouse", exact: true })
        .getAttribute("aria-pressed"),
      "true",
    );
    console.log(
      "Native input discovery, live buttons, mouse motion, XUSB and disconnect passed",
    );
    const button = (name) => p.getByRole("button", { name, exact: true });
    await p.evaluate(() => {
      window.results = [];
      window.reports = [];
      window.delayFirstReport = true;
    });
    await button("System").tap();
    for (const [width, height] of [
      [1280, 800],
      [1280, 720],
      [660, 440],
      [1160, 740],
      [1920, 1080],
      [1280, 800],
    ]) {
      await p.setViewportSize({ width, height });
      await p.waitForTimeout(100);
      if (process.env.SCREEN_DIR)
        await p.screenshot({
          path: path.join(
            process.env.SCREEN_DIR,
            "system-" + width + "-" + height + ".png",
          ),
        });
      const clipped = await p
        .locator(".system,.system .panel,.actions button")
        .evaluateAll((list) =>
          list
            .filter(
              (e) =>
                e.scrollWidth > e.clientWidth + 1 ||
                e.scrollHeight > e.clientHeight + 1,
            )
            .map((e) => [e.innerText, e.clientHeight, e.scrollHeight]),
        );
      if (clipped.length) {
        console.error(width, height, clipped);
        process.exitCode = 1;
      }
    }
    for (const label of ["Copy", "Cut", "Paste"]) await button(label).tap();
    assert.deepStrictEqual(
      await p.evaluate(() =>
        window.results.filter((v) => typeof v === "string"),
      ),
      ["Ctrl+C", "Ctrl+X", "Ctrl+V"],
    );
    const xbox = ["Select", "Xbox Home", "Start"];
    await send(0);
    for (const name of xbox) {
      assert(await button(name).isDisabled());
      const r = await button(name).boundingBox();
      await p.touchscreen.tap(r.x + r.width / 2, r.y + r.height / 2);
    }
    await p.waitForTimeout(260);
    assert.deepStrictEqual(await p.evaluate(() => window.reports), []);
    await button("Controller").tap();
    for (const name of xbox) assert(await button(name).isEnabled());
    await button("Xbox Home").tap();
    await p.waitForFunction(() => window.reports.some((r) => r[1] === 4));
    await p.waitForFunction(() => window.reports.at(-1)?.[1] === 0);
    await send(1, 1);
    const c = await p.context().newCDPSession(p);
    const point = async (name, id) => {
      let r = await button(name).boundingBox();
      return { id, x: r.x + r.width / 2, y: r.y + r.height / 2 };
    };
    const select = await point("Select", 1),
      start = await point("Start", 2);
    const touch = (type, ...touchPoints) =>
      c.send("Input.dispatchTouchEvent", { type: "touch" + type, touchPoints });
    await touch("Start", select);
    await touch("Start", select, start);
    await p.waitForFunction(() =>
      window.reports.some((r) => r[0] === 48 && r[1] === 16 && r[5] === 127),
    );
    await touch("Cancel");
    await p.waitForFunction(
      () => window.reports.at(-1)?.[0] === 0 && window.reports.at(-1)[1] === 16,
    );
    await button("Xbox Home").tap();
    await p.waitForFunction(() =>
      window.reports.some((r) => r[1] === 20 && r[5] === 127),
    );
    await p.waitForFunction(() => window.reports.at(-1)?.[1] === 16);
    await touch("Start", select);
    await p.waitForFunction(() => window.reports.at(-1)?.[0] === 32);
    await button("Mouse").press("Enter");
    await touch("Cancel");
    await p.waitForFunction(() => window.reports.at(-1)?.length === 0);
    for (const name of xbox) assert(await button(name).isDisabled());
    const count = await p.evaluate(() => window.reports.length);
    await p.waitForTimeout(450);
    assert.equal(await p.evaluate(() => window.reports.length), count);
    assert.equal(
      await p.evaluate(() => window.reports.filter((r) => !r.length).length),
      1,
    );
    await send(0);
    await button("Controller").tap();
    await p.waitForFunction(() => window.reports.at(-1)?.length === 12);
    assert.deepStrictEqual(
      await p.evaluate(() => window.reports.at(-1)),
      Array(12).fill(0),
    );
    console.log(
      "Mouse lockout, delayed Guide, multitouch, release and clean re-entry passed",
    );
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
