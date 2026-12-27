// Run with Node and @fluentui/svg-icons 1.1.348, @meteocons/{svg,svg-static} 3.0.0-next.10,
// @resvg/resvg-js 2.6.2 and pngjs 7.0.0. The Rust build uses the baked sheet.
const fs = require("node:fs");
const path = require("node:path");
const { Resvg } = require("@resvg/resvg-js");
const { PNG } = require("pngjs");

const ui = `chevron_left chevron_right chevron_up chevron_down play pause previous next
  dismiss checkmark search speaker_2 weather_sunny wifi_1 bluetooth power
  sign_out settings music_note_2 timer folder document calendar_ltr task_list_ltr
  globe weather_partly_cloudy_day pulse arrow_swap delete copy clock info
  lock_closed checkmark_circle options home mic mic_off arrow_clockwise desktop
  keyboard edit speaker_mute link`.split(/\s+/);
const weather = `clear-day clear-night partly-cloudy-day partly-cloudy-night
  cloudy overcast fog drizzle rain extreme-rain sleet snow
  extreme-snow thunderstorms-rain hail not-available`.split(/\s+/);
const atlas = new PNG({ width: 576, height: 576 });
atlas.data.fill(0);

function render(svg, width) {
  return PNG.sync.read(new Resvg(svg, { fitTo: { mode: "width", value: width } }).render().asPng());
}

function place(index, image, cell, top) {
  const x = (index % 8) * cell;
  const y = top + Math.floor(index / 8) * cell;
  PNG.bitblt(image, atlas, 0, 0, image.width, image.height, x, y);
}

ui.forEach((name, index) => {
  const style = ["play", "pause", "previous", "next"].includes(name) ? "filled" : "regular";
  const svg = fs.readFileSync(require.resolve(`@fluentui/svg-icons/icons/${name}_20_${style}.svg`));
  for (const [size, top] of [[20, 0], [40, 120]]) {
    const icon = render(svg, size);
    for (let i = 0; i < icon.data.length; i += 4) icon.data.fill(255, i, i + 3);
    place(index, icon, size, top);
  }
});

function source(pkg, name) {
  const svg = fs.readFileSync(require.resolve(`@meteocons/${pkg}/fill/${name}.svg`), "utf8");
  // Remove the export margin while keeping the relative scale of sun, cloud and rain.
  return svg.replace('viewBox="0 0 128 128"', 'viewBox="10 10 108 108"')
    .replace(/<mask\b[^>]*style="mask-type:alpha"[\s\S]*?<\/mask>/g,
      mask => mask.replace(/fill="[^"]*"/g, 'fill="white"'));
}

// Sample only the nested SMIL transforms and opacity curves used by these 15 assets.
function frame(svg, time) {
  const stack = [], out = [];
  for (const tag of svg.match(/<[^>]+>/g)) {
    if (tag.startsWith("<animate")) {
      const a = Object.fromEntries([...tag.matchAll(/(\w+)="([^"]+)"/g)].map(m => m.slice(1)));
      const t = ((time - parseFloat(a.begin)) / parseFloat(a.dur)) % 1;
      const values = a.values.split(";").map(s => s.split(" ").map(Number));
      const keys = a.keyTimes ? a.keyTimes.split(";").map(Number) : values.map((_,i)=>i/(values.length-1));
      const i = keys.findIndex(k => k > t) - 1;
      let u = (t - keys[i]) / (keys[i+1] - keys[i]);
      if (a.keySplines) u = a.dur === "1s" ? u**1.7 : u*u*(3-2*u);
      const v = values[i].map((n,j)=>n + u*(values[i+1][j]-n));
      const value = a.type ? `${a.type}(${v.join(" ")})` : Math.max(a.dur === "2s" ? 0.65 : 0, v[0]);
      const parent = stack.at(-1);
      out[parent] = out[parent].slice(0,-1) + ` ${a.attributeName}="${value}">`;
    } else {
      if (tag.startsWith("</")) stack.pop();
      else if (!tag.endsWith("/>")) stack.push(out.length);
      out.push(tag);
    }
  }
  return out.join("");
}

fs.mkdirSync(path.join(__dirname, "../assets/weather"), {recursive:true});
weather.forEach((name, index) => {
  const cropped = source("svg-static", name);
  place(index, render(cropped, 36), 36, 360);
  place(index, render(cropped, 72), 72, 432);
  if (name === "not-available") return;
  const svg = source("svg", name);
  const frames = new PNG({width:576,height:864});
  for (let i=0; i<96; i++) {
    const image = render(frame(svg, i/16), 72);
    PNG.bitblt(image,frames,0,0,72,72,(i%8)*72,Math.floor(i/8)*72);
  }
  fs.writeFileSync(path.join(__dirname, `../assets/weather/${index}.png`),PNG.sync.write(frames));
});
fs.writeFileSync(path.join(__dirname, "../assets/icons.png"), PNG.sync.write(atlas));
