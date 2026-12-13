const canvas = document.querySelector("canvas"),
  ctx = canvas.getContext("2d"),
  rad = Math.PI / 180;
const cities = [
  ["Лондон", 0, 51],
  ["Берлин", 13, 52],
  ["Каир", 31, 30],
  ["Иркутск", 104, 52],
  ["Токио", 139, 36],
  ["Сидней", 151, -34],
  ["Сан-Франциско", -122, 38],
  ["Нью-Йорк", -74, 41],
  ["Рио", -43, -23],
  ["Кейптаун", 18, -34],
];
let current = 2,
  lon = 31,
  lat = 30,
  start,
  frame,
  spinFrame,
  lastSpinTime = 0,
  pauseSpinUntil = 0,
  isVisible = true,
  points = [],
  pins = [];
const SPIN_DEG_PER_SEC = 10;
const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const clampLat = (n) => Math.max(-90, Math.min(90, n));

function stopSpin() {
  cancelAnimationFrame(spinFrame);
  spinFrame = 0;
  lastSpinTime = 0;
}

function startSpin(delayMs = 0) {
  if (reduced.matches) return;
  if (delayMs > 0) pauseSpinUntil = Math.max(pauseSpinUntil, performance.now() + delayMs);
  if (spinFrame) return;
  lastSpinTime = 0;
  function tick(now) {
    spinFrame = 0;
    if (reduced.matches || start || frame || !isVisible || document.hidden) {
      lastSpinTime = 0;
      return;
    }
    if (now >= pauseSpinUntil) {
      if (lastSpinTime > 0) {
        const dt = Math.min(0.08, (now - lastSpinTime) / 1000);
        lon = (lon - dt * SPIN_DEG_PER_SEC + 360) % 360;
        draw();
      }
      lastSpinTime = now;
    } else {
      lastSpinTime = 0;
    }
    spinFrame = requestAnimationFrame(tick);
  }
  spinFrame = requestAnimationFrame(tick);
}

const mask = new Image();
mask.onload = () => {
  const tmp = document.createElement("canvas");
  tmp.width = 1080;
  tmp.height = 540;
  const c = tmp.getContext("2d");
  c.drawImage(mask, 0, 0);
  const pixels = c.getImageData(0, 0, 1080, 540).data;
  for (let y = 4; y < 538; y += 6)
    for (let x = 0; x < 1080; x += 6) {
      if (pixels[(y * 1080 + x) * 4]) points.push([x / 3 - 180, 90 - y / 3]);
    }
  draw();
  startSpin();
};
mask.src = "land.png";
function draw() {
  const a = rad * lat,
    co = Math.cos(a),
    si = Math.sin(a);
  function project(x, y) {
    const t = (x - lon) * rad,
      b = y * rad,
      d = Math.cos(b) * Math.cos(t),
      h = Math.sin(b);
    return [
      400 + 378 * Math.cos(b) * Math.sin(t),
      400 - 378 * (h * co - d * si),
      h * si + d * co,
    ];
  }
  ctx.clearRect(0, 0, 800, 800);
  const isLight = document.documentElement.classList.contains("light");
  const gradient = ctx.createRadialGradient(290, 250, 0, 400, 400, 380);
  gradient.addColorStop(0, isLight ? "#363a42" : "#2c2f36");
  gradient.addColorStop(0.92, isLight ? "#14161a" : "#0c0d10");
  gradient.addColorStop(1, isLight ? "#5e6470" : "#4a4f59");
  ctx.fillStyle = gradient;
  ctx.beginPath();
  ctx.arc(400, 400, 380, 0, Math.PI * 2);
  ctx.fill();
  ctx.fillStyle = isLight ? "#d4d8df" : "#cfd4dc";
  for (const point of points) {
    const [x, y, z] = project(...point);
    if (z > 0) ctx.fillRect(x - 3, y - 3, 6, 6);
  }
  pins = [];
  cities.forEach(([, x, y], i) => {
    const [u, v, z] = project(x, y);
    if (z <= 0) return;
    pins.push([u, v, i]);
    for (const r of i === current ? [37, 24, 12] : [19, 10]) {
      ctx.beginPath();
      ctx.arc(u, v, r, 0, Math.PI * 2);
      ctx.fillStyle =
        r === 19
          ? "rgba(10, 11, 13, 0.75)"
          : r === 37
            ? "rgba(255, 255, 255, 0.16)"
            : r > 12
              ? "rgba(255, 255, 255, 0.34)"
              : i === current
                ? "#ffffff"
                : "#b8bec9";
      ctx.fill();
    }
  });
}
function pick(i) {
  cancelAnimationFrame(frame);
  frame = 0;
  stopSpin();
  current = (i + cities.length) % cities.length;
  const [name, x, y] = cities[current];
  document.querySelector("output").textContent = name;
  const from = lon,
    tilt = lat,
    dx = ((((x - from) % 360) + 540) % 360) - 180;
  const begin = performance.now(),
    duration = 850 + Math.hypot(dx, y - tilt) * 4;
  function rotate(now) {
    const t = reduced.matches ? 1 : Math.min(1, (now - begin) / duration);
    const ease = t * t * (3 - 2 * t);
    lon = from + dx * ease;
    lat = tilt + (y - tilt) * ease;
    draw();
    if (t < 1) {
      frame = requestAnimationFrame(rotate);
    } else {
      frame = 0;
      startSpin(2400);
    }
  }
  rotate(begin);
}
function hit(e) {
  const rect = canvas.getBoundingClientRect(),
    scale = rect.width / 800;
  let distance = e.pointerType === "touch" ? 18 : 11,
    nearest;
  for (const [x, y, i] of pins) {
    const d = Math.hypot(
      e.clientX - rect.left - x * scale,
      e.clientY - rect.top - y * scale,
    );
    if (d < distance) {
      nearest = i;
      distance = d;
    }
  }
  return nearest;
}
canvas.onpointerdown = (e) => {
  if (start || e.button !== 0) return;
  cancelAnimationFrame(frame);
  frame = 0;
  stopSpin();
  start = {
    id: e.pointerId,
    x: e.clientX,
    y: e.clientY,
    lon,
    lat,
    pin: hit(e),
    time: e.timeStamp,
    vx: 0,
    vy: 0,
  };
  canvas.setPointerCapture(e.pointerId);
};
canvas.onpointermove = (e) => {
  if (!start) {
    canvas.style.cursor = hit(e) == null ? "grab" : "pointer";
    return;
  }
  if (e.pointerId !== start.id) return;
  const x = e.clientX - start.x,
    y = e.clientY - start.y;
  if (!start.drag && Math.hypot(x, y) < 6) return;
  start.drag = true;
  canvas.style.cursor = "grabbing";
  const scale = 130 / canvas.clientWidth,
    dt = Math.max(12, e.timeStamp - start.time);
  const nextLon = start.lon - x * scale,
    nextLat = clampLat(start.lat + y * scale);
  start.vx = (nextLon - lon) / dt;
  start.vy = (nextLat - lat) / dt;
  start.time = e.timeStamp;
  lon = nextLon;
  lat = nextLat;
  draw();
};
canvas.onlostpointercapture = canvas.onpointercancel = (e) => {
  if (start?.id === e.pointerId) {
    start = null;
    canvas.style.cursor = "grab";
    startSpin(900);
  }
};
canvas.onpointerup = (e) => {
  if (start?.id !== e.pointerId) return;
  const { drag, pin, time, vx, vy, x, y } = start;
  start = null;
  canvas.style.cursor = "grab";
  if (!drag) {
    if (
      pin != null &&
      pin === hit(e) &&
      Math.hypot(e.clientX - x, e.clientY - y) < 6
    ) {
      pick(pin);
    } else {
      startSpin(600);
    }
    return;
  }
  if (reduced.matches || e.timeStamp - time > 75 || !Math.hypot(vx, vy)) {
    startSpin(900);
    return;
  }
  // Integrate exponential decay from the release position, independent of frame rate.
  const from = lon,
    tilt = lat,
    begin = performance.now();
  const speed = Math.min(1, 0.13 / Math.hypot(vx, vy));
  function coast(now) {
    const elapsed = Math.max(0, now - begin);
    const travel = speed * 145 * (1 - Math.exp(-elapsed / 145));
    lon = from + vx * travel;
    lat = clampLat(tilt + vy * travel);
    draw();
    if (elapsed < 900) {
      frame = requestAnimationFrame(coast);
    } else {
      frame = 0;
      startSpin(600);
    }
  }
  frame = requestAnimationFrame(coast);
};
if ("IntersectionObserver" in window) {
  new IntersectionObserver((entries) => {
    isVisible = entries.some((entry) => entry.isIntersecting);
    if (isVisible) startSpin();
    else stopSpin();
  }).observe(canvas);
}
document.addEventListener("visibilitychange", () => {
  if (document.hidden) stopSpin();
  else startSpin();
});
reduced.addEventListener?.("change", () => {
  if (reduced.matches) stopSpin();
  else startSpin();
});
document.querySelector("#west").onclick = () => pick(current - 1);
document.querySelector("#east").onclick = () => pick(current + 1);
document.querySelector("output").textContent = cities[current][0];
new MutationObserver(() => {
  if (points.length) draw();
}).observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
