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
          if (cmd === "report") window.reports.push(data.report);
          if (cmd === "config") return { linux: true, last: "localhost" };
          if (cmd === "status")
            return { name: "Test Host", pointer: true, gamepad: true };
          if (cmd === "pointer") window.results.push(...data.frames);
          if (cmd === "action") window.results.push(data.data.keys);
        },
      };
    });
    await p.goto("http://127.0.0.1:" + server.address().port);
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
  } catch (e) {
    console.error(e);
    process.exitCode = 1;
  } finally {
    await b?.close();
    server.close();
  }
});
