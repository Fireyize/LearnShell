/** Mixes a colour with black: a dark tint that keeps the hue readable on a true black screen. */
export const tint = (color: string, percent: number) => `color-mix(in srgb, ${color} ${percent}%, #000)`;
