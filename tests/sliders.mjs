import test from "node:test";
import assert from "node:assert/strict";
import { createSlider } from "../src/slider.ts";

for (const type of ["volume", "brightness"]) {
  test(type + " keeps the final drag value across delayed writes and polls", async () => {
    const writes = [];
    let shown;
    const slider = createSlider(type, v => shown = v, (name, value) => {
      assert.equal(name, type);
      const pending = Promise.withResolvers();
      writes.push({ value, ...pending });
      return pending.promise;
    }, assert.fail);
    const old = slider.snapshot();
    slider.sync(100, old);
    slider.begin(1);
    for (let n = 99; n >= 0; n--) slider.set(n);
    slider.sync(100, slider.snapshot());
    assert.equal(shown, 0);
    slider.end(1);
    assert.equal(writes.length, 1);
    writes[0].resolve(99);
    await writes[0].promise;
    assert.deepEqual(writes.map(w => w.value), [99, 0]);
    assert.equal(shown, 0);
    const during = slider.snapshot();
    writes[1].resolve(0);
    await writes[1].promise;
    slider.sync(100, old);
    slider.sync(99, during);
    assert.equal(shown, 0);
    slider.sync(42, slider.snapshot());
    assert.equal(shown, 42);
  });

  test(type + " handles missing change, rejection and disconnect", async () => {
    let shown;
    const errors = [];
    const slider = createSlider(type, v => shown = v, async (_, value) => {
      if (value === 15) throw Error("unavailable");
      return value - 1;
    }, message => errors.push(message));
    slider.begin(2);
    slider.set(40);
    await Promise.resolve();
    slider.sync(100, slider.snapshot());
    assert.equal(shown, 40);
    slider.end(2);
    assert.equal(shown, 39);
    slider.set(15);
    await Promise.resolve();
    assert.match(errors[0], /unavailable/);
    assert.equal(shown, 39);
    slider.set(85);
    slider.reset();
    slider.sync(12, slider.snapshot());
    await Promise.resolve();
    assert.equal(shown, 12);
  });
}
