export const ROW_HEIGHT = 32;
const MARGIN = 8;

/** Which rows to draw; a list can have thousands. */
export function visibleSlice(scrollTop: number, height: number, count: number): { from: number; to: number } {
  const from = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - MARGIN);
  const to = Math.ceil((scrollTop + height) / ROW_HEIGHT) + MARGIN;
  return { from: Math.min(from, count), to: Math.min(to, count) };
}
