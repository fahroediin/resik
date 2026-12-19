export const SAMPLE_SECONDS = 2;
export const WINDOW_SECONDS = 60;
/** 31 samples span 60 seconds. */
const SAMPLES = WINDOW_SECONDS / SAMPLE_SECONDS + 1;

export function pushHistory(history: number[], value: number): number[] {
  return [...history, value].slice(-SAMPLES);
}

const round = (n: number) => Math.round(n * 10) / 10;

/** SVG paths for percentages, newest at the right edge, on a fixed 0 to 100 scale. */
export function sparkline(values: number[], width: number, height: number) {
  if (values.length < 2) return { line: "", area: "" };
  const step = width / (SAMPLES - 1);
  const points = values.map((v, i) => {
    const x = round(width - (values.length - 1 - i) * step);
    const y = round(height - (Math.min(100, Math.max(0, v)) / 100) * height);
    return `${x} ${y}`;
  });
  const line = `M${points.join("L")}`;
  const left = points[0].split(" ")[0];
  return { line, area: `${line}L${width} ${height}L${left} ${height}Z` };
}
