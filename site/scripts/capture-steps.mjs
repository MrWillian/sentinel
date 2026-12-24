/** The parts of the capture that need neither the network nor Docker. */
import { createHash } from 'node:crypto';
import sharp from 'sharp';

/** The widget window in the `v3-expandido` scene, in device pixels at scale 2. */
export const WINDOW = { width: 680, height: 1190 };

export const assertTag = (tag) => {
  if (!/^v\d+\.\d+\.\d+$/.test(tag)) throw new Error(`capture: "${tag}" is not a vX.Y.Z tag`);
};

/** Throws unless `bytes` is the file that SHA256SUMS lists under `name`. */
export function assertChecksum(sums, name, bytes) {
  const line = sums
    .split('\n')
    .map((l) => l.trim().split(/\s+/))
    .find(([, file]) => file?.replace(/^\*/, '') === name);
  if (!line) throw new Error(`capture: SHA256SUMS has no line for ${name}`);
  if (createHash('sha256').update(bytes).digest('hex') !== line[0]) {
    throw new Error(`capture: ${name} does not match SHA256SUMS`);
  }
}

/** The window alone: the capture is the window on a white canvas, and only the canvas goes. */
export async function cropWindow(capture) {
  const { data, info } = await sharp(capture)
    .trim({ background: '#ffffff', threshold: 1 })
    .png({ compressionLevel: 9 })
    .toBuffer({ resolveWithObject: true });
  if (info.width !== WINDOW.width || info.height !== WINDOW.height) {
    throw new Error(
      `capture: the window is ${info.width}x${info.height}, not ${WINDOW.width}x${WINDOW.height}; ` +
        'update WINDOW here and the size in src/components/WidgetShot.astro and global.css',
    );
  }
  return data;
}
