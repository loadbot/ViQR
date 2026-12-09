// @ts-nocheck
import { UI_FONT_ATLAS } from "./logos.js";

/**
 * ViQR High-Performance QR Matrix, Vector SVG & Native 8-Bit / 1-Bit PNG Engine
 * Zero external dependencies — Optimized for Cloudflare Workers & V8 Isolates
 * Compliant with ISO/IEC 18004 (Numeric / Alphanumeric / UTF-8 Byte optimal segmentation)
 * and ISO/IEC 15948 (PNG Indexed Palette with Up-filter & Zlib Deflate).
 */

const MODE_NUMERIC = 1;
const MODE_ALPHANUMERIC = 2;
const MODE_BYTE = 4;

// ISO/IEC 18004 format indicator bits for ECL: L=01(1), M=00(0), Q=11(3), H=10(2)
const ECL_FORMAT_BITS = { L: 1, M: 0, Q: 3, H: 2 };
const ECL_TABLE_OFFSET = { L: 0, M: 1, Q: 2, H: 3 };

// Lookup table for 45 QR Alphanumeric characters (0-9, A-Z, space, $%*+-./:)
const ALPHANUM_CHARS = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
const ALPHANUM_MAP = new Int8Array(128).fill(-1);
for (let i = 0; i < ALPHANUM_CHARS.length; i++) {
  ALPHANUM_MAP[ALPHANUM_CHARS.charCodeAt(i)] = i;
}

// Galois Field GF(2^8) tables (primitive polynomial 0x11D)
const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);
(() => {
  let x = 1;
  for (let i = 0; i < 255; i++) {
    GF_EXP[i] = x;
    GF_EXP[i + 255] = x;
    GF_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  GF_EXP[510] = GF_EXP[0];
  GF_EXP[511] = GF_EXP[1];
})();

// Alignment pattern center coordinates for QR Versions 1..40
const ALIGNMENT_POSITIONS = [
  [],
  [6, 18], [6, 22], [6, 26], [6, 30], [6, 34],
  [6, 22, 38], [6, 24, 42], [6, 26, 46], [6, 28, 50], [6, 30, 54], [6, 32, 58], [6, 34, 62],
  [6, 26, 46, 66], [6, 26, 48, 70], [6, 26, 50, 74], [6, 30, 54, 78], [6, 30, 56, 82], [6, 30, 58, 86], [6, 34, 62, 90],
  [6, 28, 50, 72, 94], [6, 26, 50, 74, 98], [6, 30, 54, 78, 102], [6, 28, 54, 80, 106], [6, 32, 58, 84, 110], [6, 30, 58, 86, 114], [6, 34, 62, 90, 118],
  [6, 26, 50, 74, 98, 122], [6, 30, 54, 78, 102, 126], [6, 26, 52, 78, 104, 130], [6, 30, 56, 82, 108, 134], [6, 34, 60, 86, 112, 138], [6, 30, 58, 86, 114, 142], [6, 34, 62, 90, 118, 146],
  [6, 30, 54, 78, 102, 126, 150], [6, 24, 50, 76, 102, 128, 154], [6, 28, 54, 80, 106, 132, 158], [6, 32, 58, 84, 110, 136, 162], [6, 26, 54, 82, 110, 138, 166], [6, 30, 58, 86, 114, 142, 170]
];

// Reed-Solomon block definitions for Versions 1..40 × [L, M, Q, H]
// Each entry: [count1, totalWords1, dataWords1, count2?, totalWords2?, dataWords2?]
const RS_BLOCK_TABLE = [
  [1,26,19],[1,26,16],[1,26,13],[1,26,9],[1,44,34],[1,44,28],[1,44,22],[1,44,16],[1,70,55],[1,70,44],[2,35,17],[2,35,13],[1,100,80],[2,50,32],[2,50,24],[4,25,9],
  [1,134,108],[2,67,43],[2,33,15,2,34,16],[2,33,11,2,34,12],[2,86,68],[4,43,27],[4,43,19],[4,43,15],[2,98,78],[4,49,31],[2,32,14,4,33,15],[4,39,13,1,40,14],[2,121,97],[2,60,38,2,61,39],[4,40,18,2,41,19],[4,40,14,2,41,15],
  [2,146,116],[3,58,36,2,59,37],[4,36,16,4,37,17],[4,36,12,4,37,13],[2,86,68,2,87,69],[4,69,43,1,70,44],[6,43,19,2,44,20],[6,43,15,2,44,16],[4,101,81],[1,80,50,4,81,51],[4,50,22,4,51,23],[3,36,12,8,37,13],[2,116,92,2,117,93],[6,58,36,2,59,37],[4,46,20,6,47,21],[7,42,14,4,43,15],
  [4,133,107],[8,59,37,1,60,38],[8,44,20,4,45,21],[12,33,11,4,34,12],[3,145,115,1,146,116],[4,64,40,5,65,41],[11,36,16,5,37,17],[11,36,12,5,37,13],[5,109,87,1,110,88],[5,65,41,5,66,42],[5,54,24,7,55,25],[11,36,12],[5,122,98,1,123,99],[7,73,45,3,74,46],[15,43,19,2,44,20],[3,45,15,13,46,16],
  [1,135,107,5,136,108],[10,74,46,1,75,47],[1,50,22,15,51,23],[2,42,14,17,43,15],[5,150,120,1,151,121],[9,69,43,4,70,44],[17,50,22,1,51,23],[2,42,14,19,43,15],[3,141,113,4,142,114],[3,70,44,11,71,45],[17,47,21,4,48,22],[9,39,13,16,40,14],[3,135,107,5,136,108],[3,67,41,13,68,42],[15,54,24,5,55,25],[15,43,15,10,44,16],
  [4,144,116,4,145,117],[17,68,42],[17,50,22,6,51,23],[19,46,16,6,47,17],[2,139,111,7,140,112],[17,74,46],[7,54,24,16,55,25],[34,37,13],[4,151,121,5,152,122],[4,75,47,14,76,48],[11,54,24,14,55,25],[16,45,15,14,46,16],[6,147,117,4,148,118],[6,73,45,14,74,46],[11,54,24,16,55,25],[30,46,16,2,47,17],
  [8,132,106,4,133,107],[8,75,47,13,76,48],[7,54,24,22,55,25],[22,45,15,13,46,16],[10,142,114,2,143,115],[19,74,46,4,75,47],[28,50,22,6,51,23],[33,46,16,4,47,17],[8,152,122,4,153,123],[22,73,45,3,74,46],[8,53,23,26,54,24],[12,45,15,28,46,16],[3,147,117,10,148,118],[3,73,45,23,74,46],[4,54,24,31,55,25],[11,45,15,31,46,16],
  [7,146,116,7,147,117],[21,73,45,7,74,46],[1,53,23,37,54,24],[19,45,15,26,46,16],[5,145,115,10,146,116],[19,75,47,10,76,48],[15,54,24,25,55,25],[23,45,15,25,46,16],[13,145,115,3,146,116],[2,74,46,29,75,47],[42,54,24,1,55,25],[23,45,15,28,46,16],[17,145,115],[10,74,46,23,75,47],[10,54,24,35,55,25],[19,45,15,35,46,16],
  [17,145,115,1,146,116],[14,74,46,21,75,47],[29,54,24,19,55,25],[11,45,15,46,46,16],[13,145,115,6,146,116],[14,74,46,23,75,47],[44,54,24,7,55,25],[59,46,16,1,47,17],[12,151,121,7,152,122],[12,75,47,26,76,48],[39,54,24,14,55,25],[22,45,15,41,46,16],[6,151,121,14,152,122],[6,75,47,34,76,48],[46,54,24,10,55,25],[2,45,15,64,46,16],
  [17,152,122,4,153,123],[29,74,46,14,75,47],[49,54,24,10,55,25],[24,45,15,46,46,16],[4,152,122,18,153,123],[13,74,46,32,75,47],[48,54,24,14,55,25],[42,45,15,32,46,16],[20,147,117,4,148,118],[40,75,47,7,76,48],[43,54,24,22,55,25],[10,45,15,67,46,16],[19,148,118,6,149,119],[18,75,47,31,76,48],[34,54,24,34,55,25],[20,45,15,61,46,16]
];

// Precompute data bit capacities for all 40 versions × 4 ECLs
const DATA_CAPACITY_BITS = new Int32Array(160);
for (let i = 0; i < 160; i++) {
  const entry = RS_BLOCK_TABLE[i];
  let dataBytes = 0;
  for (let j = 0; j < entry.length; j += 3) {
    dataBytes += entry[j] * entry[j + 2];
  }
  DATA_CAPACITY_BITS[i] = dataBytes * 8;
}

// Cache Reed-Solomon generator polynomials by degree (divisor coefficients excluding leading 1)
const RS_POLY_CACHE = new Map();
function getRsDivisor(degree) {
  let cached = RS_POLY_CACHE.get(degree);
  if (cached) return cached;
  const poly = new Uint8Array(degree);
  poly[degree - 1] = 1;
  let root = 1;
  for (let i = 0; i < degree; i++) {
    for (let j = 0; j < degree; j++) {
      poly[j] = poly[j] ? GF_EXP[GF_LOG[poly[j]] + GF_LOG[root]] : 0;
      if (j + 1 < degree) poly[j] ^= poly[j + 1];
    }
    root = GF_EXP[GF_LOG[root] + 1];
  }
  RS_POLY_CACHE.set(degree, poly);
  return poly;
}

function computeRsRemainder(data, offset, len, degree) {
  const divisor = getRsDivisor(degree);
  const rem = new Uint8Array(degree);
  for (let i = 0; i < len; i++) {
    const factor = data[offset + i] ^ rem[0];
    rem.copyWithin(0, 1);
    rem[degree - 1] = 0;
    if (factor !== 0) {
      const logFactor = GF_LOG[factor];
      for (let j = 0; j < degree; j++) {
        if (divisor[j] !== 0) {
          rem[j] ^= GF_EXP[GF_LOG[divisor[j]] + logFactor];
        }
      }
    }
  }
  return rem;
}

function getCharCountBits(mode, versionGroup) {
  // versionGroup: 0 (v1-9), 1 (v10-26), 2 (v27-40)
  if (mode === MODE_NUMERIC) return versionGroup === 0 ? 10 : versionGroup === 1 ? 12 : 14;
  if (mode === MODE_ALPHANUMERIC) return versionGroup === 0 ? 9 : versionGroup === 1 ? 11 : 13;
  return versionGroup === 0 ? 8 : 16;
}

const textEncoder = new TextEncoder();

/**
 * Splits input string into characters with precomputed mode eligibility and UTF-8 bytes.
 */
function tokenizeContent(text) {
  const tokens = [];
  for (const ch of text) {
    const code = ch.codePointAt(0);
    const isNum = code >= 48 && code <= 57;
    const alphaVal = code < 128 ? ALPHANUM_MAP[code] : -1;
    const bytes = code < 128 ? new Uint8Array([code]) : textEncoder.encode(ch);
    tokens.push({ code, isNum, alphaVal, bytes });
  }
  return tokens;
}

/**
 * Exact O(N) 6-state Dynamic Programming optimal QR segmenter (ISO/IEC 18004 Annex J).
 * States:
 *   0: BYTE
 *   1: ALPHA_EVEN (completed pairs in current alphanumeric segment)
 *   2: ALPHA_ODD  (1 unpaired char in current alphanumeric segment)
 *   3: NUM_0      (completed triplets in current numeric segment)
 *   4: NUM_1      (1 unpaired digit in current numeric segment)
 *   5: NUM_2      (2 unpaired digits in current numeric segment)
 */
function segmentOptimal(tokens, versionGroup) {
  const n = tokens.length;
  const INF = 1e9;
  const numHdr = 4 + getCharCountBits(MODE_NUMERIC, versionGroup);
  const alphaHdr = 4 + getCharCountBits(MODE_ALPHANUMERIC, versionGroup);
  const byteHdr = 4 + getCharCountBits(MODE_BYTE, versionGroup);

  const prevState = new Int8Array(n * 6);
  let cost = [INF, INF, INF, INF, INF, INF];

  for (let i = 0; i < n; i++) {
    const tok = tokens[i];
    const nextCost = [INF, INF, INF, INF, INF, INF];
    const baseOff = i * 6;

    // Best cost before token i (any valid state)
    let minPrev = INF;
    let minPrevIdx = -1;
    if (i === 0) {
      minPrev = 0;
      minPrevIdx = -1;
    } else {
      for (let s = 0; s < 6; s++) {
        if (cost[s] < minPrev) {
          minPrev = cost[s];
          minPrevIdx = s;
        }
      }
    }

    // 1. BYTE transitions
    const byteBits = tok.bytes.length * 8;
    const startByte = minPrev + byteHdr + byteBits;
    const contByte = cost[0] + byteBits;
    if (contByte <= startByte) {
      nextCost[0] = contByte;
      prevState[baseOff + 0] = 0;
    } else {
      nextCost[0] = startByte;
      prevState[baseOff + 0] = minPrevIdx;
    }

    // 2. ALPHANUMERIC transitions
    if (tok.alphaVal >= 0) {
      // -> ALPHA_ODD (state 2): either start new segment or continue from ALPHA_EVEN (state 1)
      const startAlpha = minPrev + alphaHdr + 6;
      const contAlphaOdd = cost[1] + 6;
      if (contAlphaOdd <= startAlpha) {
        nextCost[2] = contAlphaOdd;
        prevState[baseOff + 2] = 1;
      } else {
        nextCost[2] = startAlpha;
        prevState[baseOff + 2] = minPrevIdx;
      }
      // -> ALPHA_EVEN (state 1): continue from ALPHA_ODD (state 2) (+5 bits -> 6+5 = 11 bits/pair)
      if (cost[2] < INF) {
        nextCost[1] = cost[2] + 5;
        prevState[baseOff + 1] = 2;
      }
    }

    // 3. NUMERIC transitions
    if (tok.isNum) {
      // -> NUM_1 (state 4): start new segment or continue from NUM_0 (state 3)
      const startNum = minPrev + numHdr + 4;
      const contNum1 = cost[3] + 4;
      if (contNum1 <= startNum) {
        nextCost[4] = contNum1;
        prevState[baseOff + 4] = 3;
      } else {
        nextCost[4] = startNum;
        prevState[baseOff + 4] = minPrevIdx;
      }
      // -> NUM_2 (state 5): continue from NUM_1 (state 4) (+3 bits -> 4+3 = 7 bits/2 digits)
      if (cost[4] < INF) {
        nextCost[5] = cost[4] + 3;
        prevState[baseOff + 5] = 4;
      }
      // -> NUM_0 (state 3): continue from NUM_2 (state 5) (+3 bits -> 7+3 = 10 bits/3 digits)
      if (cost[5] < INF) {
        nextCost[3] = cost[5] + 3;
        prevState[baseOff + 3] = 5;
      }
    }

    cost = nextCost;
  }

  let bestState = 0;
  let totalBits = cost[0];
  for (let s = 1; s < 6; s++) {
    if (cost[s] < totalBits) {
      totalBits = cost[s];
      bestState = s;
    }
  }

  // Backtrack to reconstruct merged segments
  const tokenModes = new Uint8Array(n);
  let cur = bestState;
  for (let i = n - 1; i >= 0; i--) {
    tokenModes[i] = cur === 0 ? MODE_BYTE : (cur === 1 || cur === 2) ? MODE_ALPHANUMERIC : MODE_NUMERIC;
    cur = prevState[i * 6 + cur];
  }

  const segments = [];
  let i = 0;
  while (i < n) {
    const mode = tokenModes[i];
    let j = i + 1;
    while (j < n && tokenModes[j] === mode) j++;
    segments.push({ mode, start: i, end: j });
    i = j;
  }

  // Verify exact bit count (guard against byte segment > 255 in v1-9)
  let exactBits = 0;
  for (const seg of segments) {
    const count = seg.end - seg.start;
    if (seg.mode === MODE_NUMERIC) {
      exactBits += numHdr + Math.floor(count / 3) * 10 + (count % 3 === 2 ? 7 : count % 3 === 1 ? 4 : 0);
    } else if (seg.mode === MODE_ALPHANUMERIC) {
      exactBits += alphaHdr + Math.floor(count / 2) * 11 + (count % 2 === 1 ? 6 : 0);
    } else {
      let byteCount = 0;
      for (let k = seg.start; k < seg.end; k++) byteCount += tokens[k].bytes.length;
      if (versionGroup === 0 && byteCount > 255) return { segments, totalBits: INF };
      exactBits += byteHdr + byteCount * 8;
    }
  }

  return { segments, totalBits: exactBits };
}

class BitStream {
  constructor(capacityBytes) {
    this.bytes = new Uint8Array(capacityBytes);
    this.bitLength = 0;
  }
  appendBits(val, numBits) {
    for (let i = numBits - 1; i >= 0; i--) {
      if ((val >>> i) & 1) {
        this.bytes[this.bitLength >>> 3] |= 0x80 >>> (this.bitLength & 7);
      }
      this.bitLength++;
    }
  }
}

function encodeCodewords(tokens, segments, version, eclOffset) {
  const versionGroup = version <= 9 ? 0 : version <= 26 ? 1 : 2;
  const rsDef = RS_BLOCK_TABLE[(version - 1) * 4 + eclOffset];

  let totalDataBytes = 0;
  let totalCodewords = 0;
  for (let i = 0; i < rsDef.length; i += 3) {
    totalCodewords += rsDef[i] * rsDef[i + 1];
    totalDataBytes += rsDef[i] * rsDef[i + 2];
  }

  const bs = new BitStream(totalDataBytes);

  for (const seg of segments) {
    bs.appendBits(seg.mode, 4);
    const ccBits = getCharCountBits(seg.mode, versionGroup);

    if (seg.mode === MODE_NUMERIC) {
      const len = seg.end - seg.start;
      bs.appendBits(len, ccBits);
      let i = seg.start;
      while (i + 3 <= seg.end) {
        const v = (tokens[i].code - 48) * 100 + (tokens[i + 1].code - 48) * 10 + (tokens[i + 2].code - 48);
        bs.appendBits(v, 10);
        i += 3;
      }
      if (seg.end - i === 2) {
        bs.appendBits((tokens[i].code - 48) * 10 + (tokens[i + 1].code - 48), 7);
      } else if (seg.end - i === 1) {
        bs.appendBits(tokens[i].code - 48, 4);
      }
    } else if (seg.mode === MODE_ALPHANUMERIC) {
      const len = seg.end - seg.start;
      bs.appendBits(len, ccBits);
      let i = seg.start;
      while (i + 2 <= seg.end) {
        bs.appendBits(tokens[i].alphaVal * 45 + tokens[i + 1].alphaVal, 11);
        i += 2;
      }
      if (seg.end - i === 1) {
        bs.appendBits(tokens[i].alphaVal, 6);
      }
    } else {
      let byteLen = 0;
      for (let k = seg.start; k < seg.end; k++) byteLen += tokens[k].bytes.length;
      bs.appendBits(byteLen, ccBits);
      for (let k = seg.start; k < seg.end; k++) {
        const bArr = tokens[k].bytes;
        for (let b = 0; b < bArr.length; b++) bs.appendBits(bArr[b], 8);
      }
    }
  }

  const capacityBits = totalDataBytes * 8;
  const terminator = Math.min(4, capacityBits - bs.bitLength);
  if (terminator > 0) bs.appendBits(0, terminator);
  if (bs.bitLength & 7) bs.appendBits(0, 8 - (bs.bitLength & 7));

  let padToggle = true;
  while (bs.bitLength < capacityBits) {
    bs.appendBits(padToggle ? 0xec : 0x11, 8);
    padToggle = !padToggle;
  }

  // Split into RS blocks and interleave
  const dataBlocks = [];
  const eccBlocks = [];
  let maxDataLen = 0;
  let eccLen = 0;
  let readOffset = 0;

  for (let i = 0; i < rsDef.length; i += 3) {
    const count = rsDef[i];
    const totalWords = rsDef[i + 1];
    const dataWords = rsDef[i + 2];
    eccLen = totalWords - dataWords;
    if (dataWords > maxDataLen) maxDataLen = dataWords;

    for (let c = 0; c < count; c++) {
      dataBlocks.push(bs.bytes.subarray(readOffset, readOffset + dataWords));
      eccBlocks.push(computeRsRemainder(bs.bytes, readOffset, dataWords, eccLen));
      readOffset += dataWords;
    }
  }

  const finalCodewords = new Uint8Array(totalCodewords);
  let writeIdx = 0;
  const numBlocks = dataBlocks.length;

  for (let i = 0; i < maxDataLen; i++) {
    for (let b = 0; b < numBlocks; b++) {
      if (i < dataBlocks[b].length) finalCodewords[writeIdx++] = dataBlocks[b][i];
    }
  }
  for (let i = 0; i < eccLen; i++) {
    for (let b = 0; b < numBlocks; b++) {
      finalCodewords[writeIdx++] = eccBlocks[b][i];
    }
  }

  return finalCodewords;
}

function getBchDigit(v) {
  let d = 0;
  while (v !== 0) {
    d++;
    v >>>= 1;
  }
  return d;
}

function calcFormatBits(eclFormat, mask) {
  const data = (eclFormat << 3) | mask;
  let rem = data << 10;
  while (getBchDigit(rem) - 11 >= 0) {
    rem ^= 0x537 << (getBchDigit(rem) - 11);
  }
  return ((data << 10) | rem) ^ 0x5412;
}

function calcVersionBits(version) {
  let rem = version << 12;
  while (getBchDigit(rem) - 13 >= 0) {
    rem ^= 0x1f25 << (getBchDigit(rem) - 13);
  }
  return (version << 12) | rem;
}

function drawFormatBits(modules, size, eclFormat, mask) {
  const bits = calcFormatBits(eclFormat, mask);
  for (let i = 0; i < 15; i++) {
    const bit = (bits >>> i) & 1;
    // Vertical copy around top-left & bottom-left
    const r1 = i < 6 ? i : i < 8 ? i + 1 : size - 15 + i;
    modules[r1 * size + 8] = bit;
    // Horizontal copy around top-right & top-left
    const c2 = i < 8 ? size - i - 1 : i < 9 ? 15 - i : 14 - i;
    modules[8 * size + c2] = bit;
  }
  modules[(size - 8) * size + 8] = 1;
}

function evaluateMaskPenalty(modules, size) {
  let penalty = 0;

  // Rule 1 & Rule 3 (Horizontal)
  for (let r = 0; r < size; r++) {
    const rowOff = r * size;
    let runColor = modules[rowOff];
    let runLen = 1;
    let bits = runColor; // 11-bit rolling window for finder-like patterns 10111010000 / 00001011101
    // Pad virtual 4 white modules on left by shifting properly only within row bounds:
    // Exact ISO/IEC 18004 Rule 3 pattern match (00001011101 or 10111010000 in modules, or 1:1:3:1:1 with 4 light on either side)
    for (let c = 1; c < size; c++) {
      const val = modules[rowOff + c];
      if (val === runColor) {
        runLen++;
        if (runLen === 5) penalty += 3;
        else if (runLen > 5) penalty += 1;
      } else {
        runColor = val;
        runLen = 1;
      }
      bits = ((bits << 1) & 0x7ff) | val;
      if (c >= 10 && (bits === 0x5d0 || bits === 0x05d)) penalty += 40;
    }
  }

  // Rule 1 & Rule 3 (Vertical)
  for (let c = 0; c < size; c++) {
    let runColor = modules[c];
    let runLen = 1;
    let bits = runColor;
    for (let r = 1; r < size; r++) {
      const val = modules[r * size + c];
      if (val === runColor) {
        runLen++;
        if (runLen === 5) penalty += 3;
        else if (runLen > 5) penalty += 1;
      } else {
        runColor = val;
        runLen = 1;
      }
      bits = ((bits << 1) & 0x7ff) | val;
      if (r >= 10 && (bits === 0x5d0 || bits === 0x05d)) penalty += 40;
    }
  }

  // Rule 2: 2x2 blocks of identical color
  for (let r = 0; r < size - 1; r++) {
    const r0 = r * size;
    const r1 = r0 + size;
    for (let c = 0; c < size - 1; c++) {
      const v = modules[r0 + c];
      if (v === modules[r0 + c + 1] && v === modules[r1 + c] && v === modules[r1 + c + 1]) {
        penalty += 3;
      }
    }
  }

  // Rule 4: Balance of dark modules
  let darkCount = 0;
  const total = size * size;
  for (let i = 0; i < total; i++) darkCount += modules[i];
  const k = Math.floor((Math.abs(darkCount * 20 - total * 10) + total - 1) / total) - 1;
  if (k > 0) penalty += k * 10;

  return penalty;
}

function testMaskBit(mask, r, c) {
  switch (mask) {
    case 0: return ((r + c) & 1) === 0;
    case 1: return (r & 1) === 0;
    case 2: return c % 3 === 0;
    case 3: return (r + c) % 3 === 0;
    case 4: return (((r >>> 1) + Math.floor(c / 3)) & 1) === 0;
    case 5: return ((r * c) & 1) + ((r * c) % 3) === 0;
    case 6: return ((((r * c) & 1) + ((r * c) % 3)) & 1) === 0;
    default: return ((((r * c) % 3) + ((r + c) & 1)) & 1) === 0;
  }
}

/**
 * Generates an optimal ISO/IEC 18004 QR matrix in flat Uint8Array (row-major, 1 = dark, 0 = light).
 */
export function createQrMatrix(content, ecl = "M", minVersion = 1) {
  if (typeof content !== "string" || content.length === 0) {
    throw new Error("QR content must be a non-empty string.");
  }
  const eclKey = String(ecl || "M").toUpperCase();
  const eclFormat = ECL_FORMAT_BITS[eclKey];
  const eclOffset = ECL_TABLE_OFFSET[eclKey];
  if (eclFormat === undefined) {
    throw new Error(`Unsupported QR error correction level: ${ecl}`);
  }

  const tokens = tokenizeContent(content);
  let chosenVersion = 0;
  let chosenSegments = null;

  const ranges = [
    [Math.max(1, minVersion), 9, 0],
    [Math.max(10, minVersion), 26, 1],
    [Math.max(27, minVersion), 40, 2]
  ];

  for (const [vStart, vEnd, vGroup] of ranges) {
    if (vStart > vEnd) continue;
    const plan = segmentOptimal(tokens, vGroup);
    for (let v = vStart; v <= vEnd; v++) {
      if (plan.totalBits <= DATA_CAPACITY_BITS[(v - 1) * 4 + eclOffset]) {
        chosenVersion = v;
        chosenSegments = plan.segments;
        break;
      }
    }
    if (chosenVersion > 0) break;
  }

  if (chosenVersion === 0) {
    throw new Error("Content exceeds maximum QR Code capacity.");
  }

  const size = chosenVersion * 4 + 17;
  const totalCells = size * size;
  const baseModules = new Uint8Array(totalCells);
  const isFunction = new Uint8Array(totalCells);

  const setFunc = (r, c, dark) => {
    const idx = r * size + c;
    baseModules[idx] = dark ? 1 : 0;
    isFunction[idx] = 1;
  };

  // 1. Finder patterns + 1-module white separators
  const drawFinder = (topR, leftC) => {
    for (let dr = -1; dr <= 7; dr++) {
      const r = topR + dr;
      if (r < 0 || r >= size) continue;
      for (let dc = -1; dc <= 7; dc++) {
        const c = leftC + dc;
        if (c < 0 || c >= size) continue;
        const dark =
          (dr >= 0 && dr <= 6 && (dc === 0 || dc === 6)) ||
          (dc >= 0 && dc <= 6 && (dr === 0 || dr === 6)) ||
          (dr >= 2 && dr <= 4 && dc >= 2 && dc <= 4);
        setFunc(r, c, dark);
      }
    }
  };
  drawFinder(0, 0);
  drawFinder(size - 7, 0);
  drawFinder(0, size - 7);

  // 2. Timing patterns
  for (let i = 8; i < size - 8; i++) {
    const dark = (i & 1) === 0;
    if (!isFunction[i * size + 6]) setFunc(i, 6, dark);
    if (!isFunction[6 * size + i]) setFunc(6, i, dark);
  }

  // 3. Alignment patterns
  const alignCoords = ALIGNMENT_POSITIONS[chosenVersion - 1];
  for (let i = 0; i < alignCoords.length; i++) {
    for (let j = 0; j < alignCoords.length; j++) {
      const cr = alignCoords[i];
      const cc = alignCoords[j];
      if (isFunction[cr * size + cc]) continue;
      for (let dr = -2; dr <= 2; dr++) {
        for (let dc = -2; dc <= 2; dc++) {
          const dark = Math.max(Math.abs(dr), Math.abs(dc)) !== 1;
          setFunc(cr + dr, cc + dc, dark);
        }
      }
    }
  }

  // 4. Reserve format information slots & dark module
  for (let i = 0; i < 15; i++) {
    const r1 = i < 6 ? i : i < 8 ? i + 1 : size - 15 + i;
    isFunction[r1 * size + 8] = 1;
    const c2 = i < 8 ? size - i - 1 : i < 9 ? 15 - i : 14 - i;
    isFunction[8 * size + c2] = 1;
  }
  setFunc(size - 8, 8, true);

  // 5. Version information (Version >= 7)
  if (chosenVersion >= 7) {
    const vBits = calcVersionBits(chosenVersion);
    for (let i = 0; i < 18; i++) {
      const dark = ((vBits >>> i) & 1) === 1;
      const a = Math.floor(i / 3);
      const b = (i % 3) + size - 11;
      setFunc(a, b, dark);
      setFunc(b, a, dark);
    }
  }

  // 6. Place interleaved data + ECC bits in zigzag scan order (once!)
  const codewords = encodeCodewords(tokens, chosenSegments, chosenVersion, eclOffset);
  const totalBits = codewords.length * 8;
  let bitIdx = 0;
  let upward = true;

  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let vert = 0; vert < size; vert++) {
      const r = upward ? size - 1 - vert : vert;
      for (let j = 0; j < 2; j++) {
        const c = right - j;
        const idx = r * size + c;
        if (!isFunction[idx]) {
          let dark = 0;
          if (bitIdx < totalBits) {
            dark = (codewords[bitIdx >>> 3] >>> (7 - (bitIdx & 7))) & 1;
            bitIdx++;
          }
          baseModules[idx] = dark;
        }
      }
    }
    upward = !upward;
  }

  // 7. Select optimal mask pattern (0..7)
  const candidate = new Uint8Array(totalCells);
  let bestModules = null;
  let bestPenalty = Infinity;

  for (let mask = 0; mask < 8; mask++) {
    candidate.set(baseModules);
    for (let r = 0; r < size; r++) {
      const rowOff = r * size;
      for (let c = 0; c < size; c++) {
        const idx = rowOff + c;
        if (!isFunction[idx] && testMaskBit(mask, r, c)) {
          candidate[idx] ^= 1;
        }
      }
    }
    drawFormatBits(candidate, size, eclFormat, mask);
    const penalty = evaluateMaskPenalty(candidate, size);
    if (penalty < bestPenalty) {
      bestPenalty = penalty;
      bestModules = new Uint8Array(candidate);
    }
  }

  return {
    version: chosenVersion,
    size,
    modules: bestModules
  };
}

function escapeXmlText(str) {
  return String(str)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function estimateCharEm(ch, isBold) {
  const base = /[WM@#%&]/.test(ch)
    ? 0.92
    : /[A-Z0-9ĐƯƠẤẦẨẪẬẮẰẲẴẶỐỒỔỖỘỚỜỞỠỢỨỪỬỮỰ]/.test(ch)
      ? 0.67
      : /[iljtI1.,:;!'|()\[\]\/\\ -]/.test(ch)
        ? 0.34
        : 0.56;
  return isBold ? base * 1.06 : base;
}

/**
 * Wraps a styled span list [{ text, bold, role }] into 1+ lines that fit within maxEmWidth,
 * breaking cleanly on spaces (or slicing unspaced long tokens) so text never overflows cardW.
 */
function wrapStyledSpans(spans, maxEmWidth) {
  // Tokenize into words preserving style
  const words = [];
  for (const sp of spans) {
    if (!sp.text) continue;
    const parts = sp.text.split(/(\s+)/);
    for (const p of parts) {
      if (!p) continue;
      let em = 0;
      for (const ch of p) em += estimateCharEm(ch, sp.bold);
      if (!/^\s+$/.test(p) && em > maxEmWidth) {
        // Split extra-long continuous token into safe chunks
        let chunk = "";
        let chunkEm = 0;
        for (const ch of p) {
          const cem = estimateCharEm(ch, sp.bold);
          if (chunk && chunkEm + cem > maxEmWidth) {
            words.push({ text: chunk, bold: sp.bold, role: sp.role, em: chunkEm, isSpace: false });
            chunk = ch;
            chunkEm = cem;
          } else {
            chunk += ch;
            chunkEm += cem;
          }
        }
        if (chunk) words.push({ text: chunk, bold: sp.bold, role: sp.role, em: chunkEm, isSpace: false });
      } else {
        words.push({ text: p, bold: sp.bold, role: sp.role, em, isSpace: /^\s+$/.test(p) });
      }
    }
  }

  const lines = [];
  let curTokens = [];
  let curEm = 0;

  for (const w of words) {
    if (curTokens.length === 0 && w.isSpace) continue;
    if (curTokens.length > 0 && curEm + w.em > maxEmWidth && !w.isSpace) {
      while (curTokens.length > 0 && curTokens[curTokens.length - 1].isSpace) curTokens.pop();
      lines.push(mergeAdjacentSpans(curTokens));
      curTokens = [w];
      curEm = w.em;
    } else {
      curTokens.push(w);
      curEm += w.em;
    }
  }
  while (curTokens.length > 0 && curTokens[curTokens.length - 1].isSpace) curTokens.pop();
  if (curTokens.length > 0) lines.push(mergeAdjacentSpans(curTokens));
  return lines;
}

function mergeAdjacentSpans(tokens) {
  const merged = [];
  for (const t of tokens) {
    const prev = merged[merged.length - 1];
    if (prev && prev.bold === t.bold && prev.role === t.role) {
      prev.text += t.text;
    } else {
      merged.push({ text: t.text, bold: t.bold, role: t.role });
    }
  }
  return merged;
}

function buildInfoTextLayout(infoDetails, cardW, startTopY, scale) {
  if (!infoDetails) return { lines: [], bottomY: startTopY };

  const maxLinePx = Math.max(80, cardW - Math.round(44 * scale));
  const specs = [];

  if (infoDetails.accountName) {
    specs.push({
      fontSize: 13.5 * scale,
      lineGap: 22 * scale,
      spans: [
        { text: "Tên chủ TK: ", bold: false, role: "muted" },
        { text: String(infoDetails.accountName), bold: true, role: "dark" }
      ]
    });
  }

  if (infoDetails.accountValue) {
    const label = infoDetails.accountLabel || "Số TK: ";
    specs.push({
      fontSize: 14.5 * scale,
      lineGap: 23 * scale,
      spans: [{ text: `${label}${infoDetails.accountValue}`, bold: true, role: "accent" }]
    });
  }

  if (infoDetails.amountText) {
    specs.push({
      fontSize: 13.5 * scale,
      lineGap: 22 * scale,
      spans: [
        { text: "Số tiền: ", bold: false, role: "muted" },
        { text: String(infoDetails.amountText), bold: true, role: "accent" }
      ]
    });
  }

  if (infoDetails.description) {
    specs.push({
      fontSize: 13.5 * scale,
      lineGap: 22 * scale,
      spans: [
        { text: "Nội dung CK: ", bold: false, role: "muted" },
        { text: String(infoDetails.description), bold: true, role: "accent" }
      ]
    });
  }

  if (infoDetails.bankFullName) {
    specs.push({
      fontSize: 12.5 * scale,
      lineGap: 21 * scale,
      spans: [{ text: String(infoDetails.bankFullName), bold: false, role: "muted" }]
    });
  }

  const outLines = [];
  let cursorY = startTopY;

  for (let i = 0; i < specs.length; i++) {
    const sp = specs[i];
    const maxEm = maxLinePx / sp.fontSize;
    const wrapped = wrapStyledSpans(sp.spans, maxEm);
    for (let wIdx = 0; wIdx < wrapped.length; wIdx++) {
      if (outLines.length > 0) {
        cursorY += wIdx === 0 ? sp.lineGap : sp.fontSize * 1.42;
      }
      outLines.push({
        fontSize: Number(sp.fontSize.toFixed(2)),
        baselineY: Math.round(cursorY),
        spans: wrapped[wIdx]
      });
    }
  }

  return {
    lines: outLines,
    bottomY: outLines.length > 0 ? Math.round(cursorY + 22 * scale) : startTopY
  };
}

/**
 * Shared layout calculator for ViQR card with 4-corner rounded viewfinder brackets,
 * optional Napas247 | Bank Logo footer, and optional Account Info block (NO center QR logo).
 */
function computeFooterCardLayout(targetWidth, moduleCount, napasLogo, bankLogo, infoDetails = null) {
  const scale = targetWidth / 500;
  const maxQrBox = Math.round(414 * scale);
  const modulePx = Math.max(1, Math.floor(maxQrBox / moduleCount));
  const qrSpan = moduleCount * modulePx;

  const bracketGap = Math.round(18 * scale);
  const cornerRadius = Math.max(6, Math.round(20 * scale));
  const cornerArm = Math.max(cornerRadius + 6, Math.round(54 * scale));
  const strokeW = Number(Math.max(1.8, 3.6 * scale).toFixed(2));
  const cornerPad = Math.ceil(strokeW / 2 + 2);

  const cardW = Math.max(Math.round(500 * scale), qrSpan + (bracketGap + cornerPad) * 2);
  const qrX = Math.floor((cardW - qrSpan) / 2);
  const qrY = Math.max(bracketGap + cornerPad, Math.round(36 * scale));

  const bx0 = qrX - bracketGap;
  const by0 = qrY - bracketGap;
  const bx1 = qrX + qrSpan + bracketGap;
  const by1 = qrY + qrSpan + bracketGap;
  const bracketSpan = bx1 - bx0;

  const hasLogos = Boolean(napasLogo && bankLogo);
  let nw = 0, nh = 0, nb64 = "", bw = 0, bh = 0, bb64 = "";
  let napasX = 0, napasY = 0, sepX = 0, sepY = 0, sepW = 0, sepH = 0, bankX = 0, bankY = 0;
  let baseBottomY = by1 + Math.round(28 * scale);

  if (hasLogos) {
    const footerCenterY = by1 + Math.round(40 * scale);
    baseBottomY = by1 + Math.round(76 * scale);

    const [nw0, nh0, ncy0, rawNb64] = napasLogo;
    const [bw0, bh0, bcy0, rawBb64] = bankLogo;
    nb64 = rawNb64;
    bb64 = rawBb64;

    let fScale = scale;
    const rawGroupW = (nw0 + 16 + 1.5 + 16 + bw0) * fScale;
    if (rawGroupW > bracketSpan) {
      fScale *= bracketSpan / rawGroupW;
    }

    nw = Math.max(1, Math.round(nw0 * fScale));
    nh = Math.max(1, Math.round(nh0 * fScale));
    const ncy = ncy0 * fScale;

    bw = Math.max(1, Math.round(bw0 * fScale));
    bh = Math.max(1, Math.round(bh0 * fScale));
    const bcy = bcy0 * fScale;

    const gap = Math.max(6, Math.round(16 * fScale));
    sepW = Math.max(1, Math.round(1.5 * fScale));
    sepH = Math.max(12, Math.round(36 * fScale));

    const totalW = nw + gap + sepW + gap + bw;
    napasX = Math.round((cardW - totalW) / 2);
    napasY = Math.round(footerCenterY - ncy);
    sepX = napasX + nw + gap;
    sepY = Math.round(footerCenterY - sepH / 2);
    bankX = sepX + sepW + gap;
    bankY = Math.round(footerCenterY - bcy);
  }

  const infoStartBaselineY = hasLogos ? by1 + Math.round(92 * scale) : by1 + Math.round(38 * scale);
  const infoBlock = buildInfoTextLayout(infoDetails, cardW, infoStartBaselineY, scale);
  const cardH = infoBlock.lines.length > 0 ? infoBlock.bottomY : baseBottomY;

  return {
    cardW, cardH,
    bx0, by0, bx1, by1,
    cornerRadius, cornerArm, strokeW, cornerPad,
    modulePx, qrSpan, qrX, qrY,
    hasLogos,
    napasX, napasY, nw, nh, nb64,
    sepX, sepY, sepW, sepH,
    bankX, bankY, bw, bh, bb64,
    infoLines: infoBlock.lines
  };
}

const MIN_RENDER_SIZE = 100;
const MAX_SVG_RENDER_SIZE = 2000;
const MAX_PNG_RENDER_SIZE = 1200;

function assertValidRenderSize(rawSize, maxAllowed = MAX_SVG_RENDER_SIZE) {
  if (rawSize === undefined || rawSize === null) return 360;
  const num = typeof rawSize === "number" ? rawSize : Number(rawSize);
  if (!Number.isInteger(num) || num < MIN_RENDER_SIZE || num > maxAllowed) {
    const err = new Error(`Kích thước ảnh (size) phải là số nguyên từ ${MIN_RENDER_SIZE} đến ${maxAllowed} px.`);
    err.code = "qr.invalid_render_size";
    throw err;
  }
  return num;
}

function sanitizeSvgHexColor(val, fallback) {
  if (typeof val !== "string") return fallback;
  const s = val.trim();
  return /^#[0-9a-fA-F]{3,8}$/.test(s) ? s : fallback;
}

/**
 * Renders ultra-compact, crisp Vector SVG (supports both plain QR and 4-corner viewfinder + Bank Logo footer).
 */
export function renderQrSvg(contentOrMatrix, options = {}) {
  const matrix = typeof contentOrMatrix === "string"
    ? createQrMatrix(contentOrMatrix, options.ecl || "M")
    : contentOrMatrix;

  const targetWidth = assertValidRenderSize(options.size !== undefined ? options.size : options.width);
  const padding = options.padding !== undefined ? Math.max(0, Math.floor(Number(options.padding) || 0)) : 4;
  const color = sanitizeSvgHexColor(options.color, "#000000");
  const background = sanitizeSvgHexColor(options.background, "#ffffff");
  const borderColor = sanitizeSvgHexColor(options.borderColor, "#005994");
  const dividerColor = sanitizeSvgHexColor(options.dividerColor, "#D5DCE4");

  const n = matrix.size;
  const modules = matrix.modules;

  // Mode 1: 4-Corner Rounded Viewfinder + Optional Napas247 | Bank Logo Footer + Optional Account Info Block
  if ((options.napasLogo && options.bankLogo) || options.infoDetails) {
    const L = computeFooterCardLayout(targetWidth, n, options.napasLogo, options.bankLogo, options.infoDetails);
    const paths = [];
    for (let r = 0; r < n; r++) {
      const rowOff = r * n;
      let c = 0;
      while (c < n) {
        if (modules[rowOff + c]) {
          const startC = c;
          c++;
          while (c < n && modules[rowOff + c]) c++;
          paths.push(`M${startC} ${r}h${c - startC}v1h-${c - startC}z`);
        } else {
          c++;
        }
      }
    }

    const { bx0, by0, bx1, by1, cornerArm: arm, cornerRadius: rad, strokeW } = L;
    const cornersD =
      `M${bx0} ${by0 + arm}V${by0 + rad}A${rad} ${rad} 0 0 1 ${bx0 + rad} ${by0}H${bx0 + arm}` +
      `M${bx1 - arm} ${by0}H${bx1 - rad}A${rad} ${rad} 0 0 1 ${bx1} ${by0 + rad}V${by0 + arm}` +
      `M${bx0} ${by1 - arm}V${by1 - rad}A${rad} ${rad} 0 0 0 ${bx0 + rad} ${by1}H${bx0 + arm}` +
      `M${bx1 - arm} ${by1}H${bx1 - rad}A${rad} ${rad} 0 0 0 ${bx1} ${by1 - rad}V${by1 - arm}`;

    const footerSvg = L.hasLogos
      ? `<image href="data:image/png;base64,${L.nb64}" x="${L.napasX}" y="${L.napasY}" width="${L.nw}" height="${L.nh}"/>` +
        `<rect x="${L.sepX}" y="${L.sepY}" width="${L.sepW}" height="${L.sepH}" fill="${dividerColor}"/>` +
        `<image href="data:image/png;base64,${L.bb64}" x="${L.bankX}" y="${L.bankY}" width="${L.bw}" height="${L.bh}"/>`
      : "";

    let infoSvg = "";
    if (L.infoLines.length > 0) {
      const cx = Number((L.cardW / 2).toFixed(1));
      const roleColors = { muted: "#64748B", dark: "#0F172A", accent: borderColor };
      const textEls = L.infoLines.map((ln) => {
        const tspans = ln.spans
          .map((sp) => {
            const fill = roleColors[sp.role] || "#0F172A";
            const fw = sp.bold ? ` font-weight="700"` : "";
            return `<tspan fill="${fill}"${fw}>${escapeXmlText(sp.text)}</tspan>`;
          })
          .join("");
        return `<text x="${cx}" y="${ln.baselineY}" font-size="${ln.fontSize}">${tspans}</text>`;
      });
      infoSvg =
        `<g text-anchor="middle" font-family="-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,Helvetica,Arial,sans-serif">` +
        textEls.join("") +
        `</g>`;
    }

    return (
      `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${L.cardW} ${L.cardH}" width="${L.cardW}" height="${L.cardH}">` +
      `<rect width="${L.cardW}" height="${L.cardH}" fill="${background}"/>` +
      `<path d="${cornersD}" fill="none" stroke="${borderColor}" stroke-width="${strokeW}" stroke-linecap="round" stroke-linejoin="round"/>` +
      `<svg x="${L.qrX}" y="${L.qrY}" width="${L.qrSpan}" height="${L.qrSpan}" viewBox="0 0 ${n} ${n}" shape-rendering="crispEdges">` +
      `<path fill="${color}" d="${paths.join("")}"/>` +
      `</svg>` +
      footerSvg +
      infoSvg +
      `</svg>`
    );
  }

  // Mode 2: Plain Square QR Only
  const height = options.height || options.size || targetWidth;
  const viewSize = n + padding * 2;
  const paths = [];
  for (let r = 0; r < n; r++) {
    const rowOff = r * n;
    const y = r + padding;
    let c = 0;
    while (c < n) {
      if (modules[rowOff + c]) {
        const startC = c;
        c++;
        while (c < n && modules[rowOff + c]) c++;
        const runLen = c - startC;
        paths.push(`M${startC + padding} ${y}h${runLen}v1h-${runLen}z`);
      } else {
        c++;
      }
    }
  }

  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${viewSize} ${viewSize}" width="${targetWidth}" height="${height}" shape-rendering="crispEdges">` +
    `<rect width="${viewSize}" height="${viewSize}" fill="${background}"/>` +
    `<path fill="${color}" d="${paths.join("")}"/>` +
    `</svg>`
  );
}

// Precomputed CRC32 lookup table for PNG chunk integrity
const PNG_CRC32_TABLE = new Uint32Array(256);
for (let i = 0; i < 256; i++) {
  let c = i;
  for (let k = 0; k < 8; k++) {
    c = (c & 1) ? (0xedb88320 ^ (c >>> 1)) : (c >>> 1);
  }
  PNG_CRC32_TABLE[i] = c >>> 0;
}

function crc32Png(typeBytes, dataBytes) {
  let crc = 0xffffffff;
  for (let i = 0; i < 4; i++) {
    crc = PNG_CRC32_TABLE[(crc ^ typeBytes[i]) & 0xff] ^ (crc >>> 8);
  }
  for (let i = 0; i < dataBytes.length; i++) {
    crc = PNG_CRC32_TABLE[(crc ^ dataBytes[i]) & 0xff] ^ (crc >>> 8);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function parseHexRgb(hex, fallback) {
  if (typeof hex !== "string") return fallback;
  let clean = hex.trim().replace(/^#/, "");
  if (clean.length === 3) {
    clean = clean[0] + clean[0] + clean[1] + clean[1] + clean[2] + clean[2];
  }
  if (!/^[0-9a-fA-F]{6}$/.test(clean)) return fallback;
  const num = parseInt(clean, 16);
  return [(num >>> 16) & 0xff, (num >>> 8) & 0xff, num & 0xff];
}

function zlibStoreFallback(raw) {
  // Pure-JS RFC 1950 Zlib wrapper with Stored Deflate blocks (fallback if CompressionStream unavailable)
  const maxBlock = 65535;
  const numBlocks = Math.max(1, Math.ceil(raw.length / maxBlock));
  const out = new Uint8Array(2 + numBlocks * 5 + raw.length + 4);
  out[0] = 0x78;
  out[1] = 0x01;
  let pos = 2;
  let offset = 0;
  for (let b = 0; b < numBlocks; b++) {
    const isLast = b === numBlocks - 1 ? 1 : 0;
    const len = Math.min(maxBlock, raw.length - offset);
    const nlen = (~len) & 0xffff;
    out[pos++] = isLast;
    out[pos++] = len & 0xff;
    out[pos++] = (len >>> 8) & 0xff;
    out[pos++] = nlen & 0xff;
    out[pos++] = (nlen >>> 8) & 0xff;
    out.set(raw.subarray(offset, offset + len), pos);
    pos += len;
    offset += len;
  }
  // Adler-32 checksum
  let s1 = 1;
  let s2 = 0;
  let i = 0;
  while (i < raw.length) {
    const end = Math.min(i + 5552, raw.length);
    while (i < end) {
      s1 += raw[i++];
      s2 += s1;
    }
    s1 %= 65521;
    s2 %= 65521;
  }
  const adler = ((s2 << 16) | s1) >>> 0;
  out[pos++] = (adler >>> 24) & 0xff;
  out[pos++] = (adler >>> 16) & 0xff;
  out[pos++] = (adler >>> 8) & 0xff;
  out[pos++] = adler & 0xff;
  return out;
}

async function compressZlib(raw) {
  if (typeof CompressionStream !== "undefined") {
    const cs = new CompressionStream("deflate");
    const writer = cs.writable.getWriter();
    writer.write(raw);
    writer.close();
    const buf = await new Response(cs.readable).arrayBuffer();
    return new Uint8Array(buf);
  }
  return zlibStoreFallback(raw);
}

// In-memory Isolate caches for decoded embedded logos, font atlas, and combined 8-bit Indexed Palettes
const DECODED_LOGO_CACHE = new Map();
const CARD_PALETTE_CACHE = new Map();
let DECODED_FONT_PROMISE = null;
let nextDecodedLogoId = 1;

async function inflateBase64Bytes(b64) {
  const binStr = atob(b64);
  const bytes = new Uint8Array(binStr.length);
  for (let i = 0; i < binStr.length; i++) bytes[i] = binStr.charCodeAt(i);
  const ds = new DecompressionStream("deflate");
  const writer = ds.writable.getWriter();
  writer.write(bytes);
  writer.close();
  return new Uint8Array(await new Response(ds.readable).arrayBuffer());
}

function parsePackedFontWeight(buf) {
  const dv = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  const count = dv.getUint16(0, true);
  const glyphs = new Map();
  let metaPos = 2;
  let alphaNibOff = (2 + count * 8) * 2;

  for (let i = 0; i < count; i++) {
    const code = dv.getUint16(metaPos, true);
    const adv = dv.getUint16(metaPos + 2, true) / 16;
    const ox = dv.getInt8(metaPos + 4);
    const oy = dv.getInt8(metaPos + 5);
    const w = buf[metaPos + 6];
    const h = buf[metaPos + 7];
    metaPos += 8;

    const totalPx = w * h;
    const px = new Uint8Array(totalPx);
    for (let k = 0; k < totalPx; k++) {
      const nib = alphaNibOff + k;
      const b = buf[nib >>> 1];
      px[k] = (nib & 1) === 0 ? (b >>> 4) : (b & 0x0f);
    }
    alphaNibOff += totalPx + (totalPx & 1);
    glyphs.set(code, { adv, ox, oy, w, h, px });
  }
  return glyphs;
}

function getDecodedFontAtlas() {
  if (!DECODED_FONT_PROMISE) {
    DECODED_FONT_PROMISE = Promise.all([
      inflateBase64Bytes(UI_FONT_ATLAS.regular),
      inflateBase64Bytes(UI_FONT_ATLAS.bold)
    ])
      .then(([regBuf, boldBuf]) => ({
        em: UI_FONT_ATLAS.em,
        baseline: UI_FONT_ATLAS.baseline,
        regular: parsePackedFontWeight(regBuf),
        bold: parsePackedFontWeight(boldBuf)
      }))
      .catch((err) => {
        DECODED_FONT_PROMISE = null;
        throw err;
      });
  }
  return DECODED_FONT_PROMISE;
}

async function decodeEmbeddedLogoRgb(b64) {
  const cached = DECODED_LOGO_CACHE.get(b64);
  if (cached) return cached;

  const binStr = atob(b64);
  const bytes = new Uint8Array(binStr.length);
  for (let i = 0; i < binStr.length; i++) bytes[i] = binStr.charCodeAt(i);

  const dv = new DataView(bytes.buffer);
  let pos = 8;
  let width = 0, height = 0, plte = null, idat = null;
  while (pos < bytes.length) {
    const len = dv.getUint32(pos, false);
    const t = String.fromCharCode(bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]);
    const chunk = bytes.subarray(pos + 8, pos + 8 + len);
    if (t === "IHDR") {
      width = dv.getUint32(pos + 8, false);
      height = dv.getUint32(pos + 12, false);
    } else if (t === "PLTE") {
      plte = chunk;
    } else if (t === "IDAT") {
      idat = chunk;
    } else if (t === "IEND") {
      break;
    }
    pos += 12 + len;
  }

  const ds = new DecompressionStream("deflate");
  const writer = ds.writable.getWriter();
  writer.write(idat);
  writer.close();
  const raw = new Uint8Array(await new Response(ds.readable).arrayBuffer());

  const stride = 1 + width; // Guaranteed Filter 0, 8-bit Indexed by build_logos
  const rgb = new Uint8Array(width * height * 3);
  for (let y = 0; y < height; y++) {
    const srcOff = y * stride + 1;
    const dstOff = y * width * 3;
    for (let x = 0; x < width; x++) {
      const pIdx = raw[srcOff + x] * 3;
      const o = dstOff + x * 3;
      rgb[o] = plte[pIdx];
      rgb[o + 1] = plte[pIdx + 1];
      rgb[o + 2] = plte[pIdx + 2];
    }
  }

  const result = { id: nextDecodedLogoId++, width, height, rgb, plte };
  if (DECODED_LOGO_CACHE.size >= 80) DECODED_LOGO_CACHE.clear();
  DECODED_LOGO_CACHE.set(b64, result);
  return result;
}

const DARK_TEXT_RGB = [15, 23, 42];     // #0F172A (Crisp deep slate for account_name)
const MUTED_TEXT_RGB = [100, 116, 139]; // #64748B (Harmonious muted slate for labels & bank name)

function getOrCreateCardPalette(napasDec, bankDec, bgRgb, fgRgb, borderRgb, dividerRgb) {
  const nId = napasDec ? napasDec.id : 0;
  const bId = bankDec ? bankDec.id : 0;
  const palKey = `${nId}:${bId}|${bgRgb}|${fgRgb}|${borderRgb}|${dividerRgb}`;
  const cached = CARD_PALETTE_CACHE.get(palKey);
  if (cached) return cached;

  // Fixed indices:
  // 0: background (#FFFFFF)
  // 1: QR foreground (#000000)
  // 2..9: 8 anti-aliased alpha levels (1/8..8/8) of borderRgb (#005994 corners & accent text)
  // 10: footer divider (#D5DCE4)
  // 11..18: 8 anti-aliased alpha levels (1/8..8/8) of DARK_TEXT_RGB (#0F172A)
  // 19..26: 8 anti-aliased alpha levels (1/8..8/8) of MUTED_TEXT_RGB (#64748B)
  // 27..N: unique colors from Napas247 + Bank Logo palettes (guaranteed <= 155 colors total)
  const colors = [bgRgb, fgRgb];
  const pushRamp = (targetRgb) => {
    for (let step = 1; step <= 8; step++) {
      const a = step / 8;
      const inv = 1 - a;
      colors.push([
        Math.round(targetRgb[0] * a + bgRgb[0] * inv),
        Math.round(targetRgb[1] * a + bgRgb[1] * inv),
        Math.round(targetRgb[2] * a + bgRgb[2] * inv)
      ]);
    }
  };
  pushRamp(borderRgb);        // indices 2..9
  colors.push(dividerRgb);    // index 10
  pushRamp(DARK_TEXT_RGB);    // indices 11..18
  pushRamp(MUTED_TEXT_RGB);   // indices 19..26

  const seen = new Set();
  for (const c of colors) seen.add((c[0] << 16) | (c[1] << 8) | c[2]);

  const addPlte = (plteBytes) => {
    if (!plteBytes) return;
    for (let i = 0; i < plteBytes.length && colors.length < 256; i += 3) {
      const r = plteBytes[i], g = plteBytes[i + 1], b = plteBytes[i + 2];
      const k = (r << 16) | (g << 8) | b;
      if (!seen.has(k)) {
        seen.add(k);
        colors.push([r, g, b]);
      }
    }
  };
  if (napasDec) addPlte(napasDec.plte);
  if (bankDec) addPlte(bankDec.plte);

  const plteChunk = new Uint8Array(colors.length * 3);
  for (let i = 0; i < colors.length; i++) {
    plteChunk[i * 3] = colors[i][0];
    plteChunk[i * 3 + 1] = colors[i][1];
    plteChunk[i * 3 + 2] = colors[i][2];
  }

  // Lazy memoized 15-bit (5-5-5) RGB -> nearest palette index LUT for ultra-fast O(1) logo blitting
  const lut15 = new Int16Array(32768).fill(-1);
  const entry = { colors, plteChunk, lut15 };
  if (CARD_PALETTE_CACHE.size >= 80) CARD_PALETTE_CACHE.clear();
  CARD_PALETTE_CACHE.set(palKey, entry);
  return entry;
}

function nearestPaletteIndex(pal, r, g, b) {
  const key15 = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
  let idx = pal.lut15[key15];
  if (idx >= 0) return idx;

  const colors = pal.colors;
  let best = 0;
  let bestDist = Infinity;
  for (let i = 0; i < colors.length; i++) {
    const dr = r - colors[i][0];
    const dg = g - colors[i][1];
    const db = b - colors[i][2];
    const d = dr * dr + dg * dg + db * db;
    if (d < bestDist) {
      bestDist = d;
      best = i;
      if (d === 0) break;
    }
  }
  pal.lut15[key15] = best;
  return best;
}

function fillRectIdx(canvas, canvasW, canvasH, rx, ry, rw, rh, colorIdx) {
  const x0 = Math.max(0, rx);
  const y0 = Math.max(0, ry);
  const x1 = Math.min(canvasW, rx + rw);
  const y1 = Math.min(canvasH, ry + rh);
  if (x0 >= x1 || y0 >= y1) return;
  for (let y = y0; y < y1; y++) {
    canvas.fill(colorIdx, y * canvasW + x0, y * canvasW + x1);
  }
}

function blitLogoBilinearIdx(canvas, canvasW, canvasH, src, dstX, dstY, dstW, dstH, pal, isWhiteBg) {
  const sw = src.width, sh = src.height, srgb = src.rgb;
  const scaleX = sw / dstW;
  const scaleY = sh / dstH;

  for (let dy = 0; dy < dstH; dy++) {
    const py = dstY + dy;
    if (py < 0 || py >= canvasH) continue;
    const rowOff = py * canvasW;
    const sy = (dy + 0.5) * scaleY - 0.5;
    const y0 = Math.max(0, Math.min(sh - 1, Math.floor(sy)));
    const y1 = Math.min(sh - 1, y0 + 1);
    const wy = Math.max(0, sy - y0);
    const wy0 = 1 - wy;

    for (let dx = 0; dx < dstW; dx++) {
      const px = dstX + dx;
      if (px < 0 || px >= canvasW) continue;
      const sx = (dx + 0.5) * scaleX - 0.5;
      const x0 = Math.max(0, Math.min(sw - 1, Math.floor(sx)));
      const x1 = Math.min(sw - 1, x0 + 1);
      const wx = Math.max(0, sx - x0);
      const wx0 = 1 - wx;

      const i00 = (y0 * sw + x0) * 3;
      const i10 = (y0 * sw + x1) * 3;
      const i01 = (y1 * sw + x0) * 3;
      const i11 = (y1 * sw + x1) * 3;

      const w00 = wx0 * wy0, w10 = wx * wy0, w01 = wx0 * wy, w11 = wx * wy;
      const r = Math.round(srgb[i00] * w00 + srgb[i10] * w10 + srgb[i01] * w01 + srgb[i11] * w11);
      const g = Math.round(srgb[i00 + 1] * w00 + srgb[i10 + 1] * w10 + srgb[i01 + 1] * w01 + srgb[i11 + 1] * w11);
      const b = Math.round(srgb[i00 + 2] * w00 + srgb[i10 + 2] * w10 + srgb[i01 + 2] * w01 + srgb[i11 + 2] * w11);

      if (isWhiteBg && r >= 251 && g >= 251 && b >= 251) continue;
      canvas[rowOff + px] = nearestPaletteIndex(pal, r, g, b);
    }
  }
}

/**
 * Analytical Signed-Distance-Field (SDF) anti-aliased renderer for 4 rounded viewfinder corners
 * writing directly to 8-bit Indexed palette levels 2..9 (0 RGB math!).
 */
function drawRoundedViewfinderCornersIdx(canvas, canvasW, canvasH, L) {
  const { bx0, by0, bx1, by1, cornerRadius: R, cornerArm: A, strokeW } = L;
  const halfStroke = strokeW / 2;
  const pad = Math.ceil(halfStroke + 2);
  const maxLocal = A + pad;

  const setPixel = (px, py, idx) => {
    if (px >= 0 && px < canvasW && py >= 0 && py < canvasH) {
      canvas[py * canvasW + px] = idx;
    }
  };

  for (let v = -pad; v <= maxLocal; v++) {
    for (let u = -pad; u <= maxLocal; u++) {
      if (u > R + pad && v > pad) continue;

      const cx = u < R ? R : u > A ? A : u;
      const distH = Math.hypot(u - cx, v);

      const cy = v < R ? R : v > A ? A : v;
      const distV = Math.hypot(u, v - cy);

      let dist = distH < distV ? distH : distV;
      if (u <= R && v <= R) {
        const distArc = Math.abs(Math.hypot(u - R, v - R) - R);
        if (distArc < dist) dist = distArc;
      }

      const alpha = Math.max(0, Math.min(1, halfStroke + 0.5 - dist));
      const level = Math.round(alpha * 8);
      if (level <= 0) continue;

      const palIdx = 1 + level; // Palette indices 2..9
      setPixel(bx0 + u, by0 + v, palIdx);
      setPixel(bx1 - u, by0 + v, palIdx);
      setPixel(bx0 + u, by1 - v, palIdx);
      setPixel(bx1 - u, by1 - v, palIdx);
    }
  }
}

function sampleGlyphZeroPadded(w, h, px, sx, sy) {
  const x0 = Math.floor(sx);
  const y0 = Math.floor(sy);
  if (x0 >= w || x0 < -1 || y0 >= h || y0 < -1) return 0;
  const wx = sx - x0;
  const wy = sy - y0;
  const wx0 = 1 - wx;
  const wy0 = 1 - wy;

  if (x0 >= 0 && x0 + 1 < w && y0 >= 0 && y0 + 1 < h) {
    const r0 = y0 * w + x0;
    const r1 = r0 + w;
    return (
      px[r0] * wx0 * wy0 +
      px[r0 + 1] * wx * wy0 +
      px[r1] * wx0 * wy +
      px[r1 + 1] * wx * wy
    );
  }

  const v00 = x0 >= 0 && y0 >= 0 ? px[y0 * w + x0] : 0;
  const v10 = x0 + 1 < w && y0 >= 0 ? px[y0 * w + x0 + 1] : 0;
  const v01 = x0 >= 0 && y0 + 1 < h ? px[(y0 + 1) * w + x0] : 0;
  const v11 = x0 + 1 < w && y0 + 1 < h ? px[(y0 + 1) * w + x0 + 1] : 0;
  return v00 * wx0 * wy0 + v10 * wx * wy0 + v01 * wx0 * wy + v11 * wx * wy;
}

/**
 * Renders centered, anti-aliased multi-style Vietnamese text lines directly onto the 8-bit Indexed Canvas.
 */
function drawInfoLinesIdx(canvas, canvasW, canvasH, infoLines, fontAtlas) {
  // Ramp start indices in PLTE: accent = 2, dark = 11, muted = 19 (each has 8 levels: base..base+7)
  const roleRampBase = { accent: 2, dark: 11, muted: 19 };
  const maxSafeW = canvasW - Math.max(12, Math.round(canvasW * 0.06));
  const fallbackGlyph = fontAtlas.regular.get(63); // '?'

  for (const line of infoLines) {
    let fScale = line.fontSize / fontAtlas.em;

    // Measure exact pixel width of the line using glyph advance metrics
    let rawUnitsW = 0;
    for (const sp of line.spans) {
      const map = sp.bold ? fontAtlas.bold : fontAtlas.regular;
      for (const ch of sp.text) {
        const g = map.get(ch.codePointAt(0)) || fontAtlas.regular.get(ch.codePointAt(0)) || fallbackGlyph;
        if (g) rawUnitsW += g.adv;
      }
    }

    let linePxW = rawUnitsW * fScale;
    if (linePxW > maxSafeW && linePxW > 0) {
      fScale *= maxSafeW / linePxW;
      linePxW = maxSafeW;
    }

    let penX = (canvasW - linePxW) / 2;
    const invScale = 1 / fScale;
    const originY = line.baselineY - fontAtlas.baseline * fScale;
    const useSupersample = fScale < 0.55;

    for (const sp of line.spans) {
      const map = sp.bold ? fontAtlas.bold : fontAtlas.regular;
      const rampBase = roleRampBase[sp.role] || 11;

      for (const ch of sp.text) {
        const g = map.get(ch.codePointAt(0)) || fontAtlas.regular.get(ch.codePointAt(0)) || fallbackGlyph;
        if (!g) continue;

        const gw = g.w, gh = g.h, gpx = g.px;
        if (gw > 0 && gh > 0) {
          const gx0 = penX + g.ox * fScale;
          const gy0 = originY + g.oy * fScale;
          const gx1 = gx0 + gw * fScale;
          const gy1 = gy0 + gh * fScale;

          const pyStart = Math.max(0, Math.floor(gy0));
          const pyEnd = Math.min(canvasH - 1, Math.ceil(gy1) - 1);
          const pxStart = Math.max(0, Math.floor(gx0));
          const pxEnd = Math.min(canvasW - 1, Math.ceil(gx1) - 1);

          if (useSupersample) {
            for (let py = pyStart; py <= pyEnd; py++) {
              const rowOff = py * canvasW;
              const syA = (py + 0.25 - gy0) * invScale - 0.5;
              const syB = (py + 0.75 - gy0) * invScale - 0.5;
              for (let px = pxStart; px <= pxEnd; px++) {
                const sxA = (px + 0.25 - gx0) * invScale - 0.5;
                const sxB = (px + 0.75 - gx0) * invScale - 0.5;
                const a15 =
                  (sampleGlyphZeroPadded(gw, gh, gpx, sxA, syA) +
                    sampleGlyphZeroPadded(gw, gh, gpx, sxB, syA) +
                    sampleGlyphZeroPadded(gw, gh, gpx, sxA, syB) +
                    sampleGlyphZeroPadded(gw, gh, gpx, sxB, syB)) *
                  0.25;
                const level = ((a15 * 8) / 15 + 0.5) | 0;
                if (level <= 0) continue;

                const idx = rowOff + px;
                const prev = canvas[idx];
                if (prev === 0) {
                  canvas[idx] = rampBase + level - 1;
                } else if (prev >= rampBase && prev < rampBase + 8) {
                  const combined = prev - rampBase + 1 + level;
                  canvas[idx] = rampBase + (combined > 8 ? 8 : combined) - 1;
                } else if (level >= 5) {
                  canvas[idx] = rampBase + level - 1;
                }
              }
            }
          } else {
            for (let py = pyStart; py <= pyEnd; py++) {
              const rowOff = py * canvasW;
              const sy = (py + 0.5 - gy0) * invScale - 0.5;
              for (let px = pxStart; px <= pxEnd; px++) {
                const sx = (px + 0.5 - gx0) * invScale - 0.5;
                const a15 = sampleGlyphZeroPadded(gw, gh, gpx, sx, sy);
                const level = ((a15 * 8) / 15 + 0.5) | 0;
                if (level <= 0) continue;

                const idx = rowOff + px;
                const prev = canvas[idx];
                if (prev === 0) {
                  canvas[idx] = rampBase + level - 1;
                } else if (prev >= rampBase && prev < rampBase + 8) {
                  const combined = prev - rampBase + 1 + level;
                  canvas[idx] = rampBase + (combined > 8 ? 8 : combined) - 1;
                } else if (level >= 5) {
                  canvas[idx] = rampBase + level - 1;
                }
              }
            }
          }
        }
        penX += g.adv * fScale;
      }
    }
  }
}

async function renderFramedFooterPng(matrix, options) {
  const targetWidth = assertValidRenderSize(
    options.size !== undefined ? options.size : options.width,
    MAX_PNG_RENDER_SIZE
  );
  const fgRgb = parseHexRgb(options.color, [0, 0, 0]);
  const bgRgb = parseHexRgb(options.background, [255, 255, 255]);
  const borderRgb = parseHexRgb(options.borderColor, [0, 89, 148]);
  const dividerRgb = parseHexRgb(options.dividerColor, [213, 220, 228]);
  const isWhiteBg = bgRgb[0] === 255 && bgRgb[1] === 255 && bgRgb[2] === 255;

  const n = matrix.size;
  const modules = matrix.modules;
  const L = computeFooterCardLayout(targetWidth, n, options.napasLogo, options.bankLogo, options.infoDetails);

  const [napasDecoded, bankDecoded, fontAtlas] = await Promise.all([
    L.hasLogos ? decodeEmbeddedLogoRgb(L.nb64) : Promise.resolve(null),
    L.hasLogos ? decodeEmbeddedLogoRgb(L.bb64) : Promise.resolve(null),
    L.infoLines.length > 0 ? getDecodedFontAtlas() : Promise.resolve(null)
  ]);
  const pal = getOrCreateCardPalette(napasDecoded, bankDecoded, bgRgb, fgRgb, borderRgb, dividerRgb);

  // 1-byte-per-pixel Indexed Canvas (already zero-initialized = palette index 0 = background!)
  const canvas = new Uint8Array(L.cardW * L.cardH);

  // 1. Draw smooth anti-aliased 4-corner rounded viewfinder brackets (indices 2..9)
  drawRoundedViewfinderCornersIdx(canvas, L.cardW, L.cardH, L);

  // 2. Draw crisp QR modules (index 1, no center logo)
  for (let r = 0; r < n; r++) {
    const rowOff = r * n;
    const firstY = L.qrY + r * L.modulePx;
    const firstRowStart = firstY * L.cardW;
    for (let c = 0; c < n; c++) {
      if (modules[rowOff + c]) {
        const sx = firstRowStart + L.qrX + c * L.modulePx;
        canvas.fill(1, sx, sx + L.modulePx);
      }
    }
    const sliceStart = firstRowStart + L.qrX;
    const sliceEnd = sliceStart + L.qrSpan;
    for (let dy = 1; dy < L.modulePx; dy++) {
      canvas.copyWithin((firstY + dy) * L.cardW + L.qrX, sliceStart, sliceEnd);
    }
  }

  // 3. Draw optional Napas247 | Subtle Gray Separator (index 10) | Bank Logo footer
  if (L.hasLogos && napasDecoded && bankDecoded) {
    blitLogoBilinearIdx(canvas, L.cardW, L.cardH, napasDecoded, L.napasX, L.napasY, L.nw, L.nh, pal, isWhiteBg);
    fillRectIdx(canvas, L.cardW, L.cardH, L.sepX, L.sepY, L.sepW, L.sepH, 10);
    blitLogoBilinearIdx(canvas, L.cardW, L.cardH, bankDecoded, L.bankX, L.bankY, L.bw, L.bh, pal, isWhiteBg);
  }

  // 4. Draw optional Account Info Block below footer
  if (L.infoLines.length > 0 && fontAtlas) {
    drawInfoLinesIdx(canvas, L.cardW, L.cardH, L.infoLines, fontAtlas);
  }

  // 4. Encode 8-bit Indexed PNG (colorType=3, bitDepth=8) with Filter 2 (Up)
  // Fast-skip identical repeated QR & margin rows (zero-initialized raw buffer already holds 0x00!)
  const stride = 1 + L.cardW;
  const raw = new Uint8Array(L.cardH * stride);
  raw[0] = 0;
  raw.set(canvas.subarray(0, L.cardW), 1);

  const cornerPad = L.cornerPad;
  const topBlankEnd = Math.max(1, Math.min(L.qrY, L.by0 - cornerPad));
  const safeQrRepeatTop = Math.max(L.qrY + 1, L.by0 + L.cornerArm + cornerPad + 2);
  const safeQrRepeatBot = Math.min(L.qrY + L.qrSpan, L.by1 - L.cornerArm - cornerPad);

  for (let y = 1; y < L.cardH; y++) {
    const outRow = y * stride;
    raw[outRow] = 2; // Filter 2 (Up)

    // Skip rows guaranteed bit-for-bit identical to y-1 (pure background top margin & interior repeated QR scanlines)
    if (y < topBlankEnd) continue;
    if (y >= safeQrRepeatTop && y < safeQrRepeatBot && (y - L.qrY) % L.modulePx !== 0) continue;

    const curOff = y * L.cardW;
    const prevOff = curOff - L.cardW;
    for (let x = 0; x < L.cardW; x++) {
      raw[outRow + 1 + x] = (canvas[curOff + x] - canvas[prevOff + x]) & 0xff;
    }
  }

  const idatData = await compressZlib(raw);
  const plteBytes = pal.plteChunk;
  const png = new Uint8Array(8 + 25 + (12 + plteBytes.length) + (12 + idatData.length) + 12);
  const view = new DataView(png.buffer);
  png.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0);
  let pos = 8;

  const writeChunk = (typeChars, data) => {
    view.setUint32(pos, data.length, false);
    png.set(typeChars, pos + 4);
    if (data.length > 0) png.set(data, pos + 8);
    view.setUint32(pos + 8 + data.length, crc32Png(typeChars, data), false);
    pos += 12 + data.length;
  };

  const ihdr = new Uint8Array(13);
  const ihdrView = new DataView(ihdr.buffer);
  ihdrView.setUint32(0, L.cardW, false);
  ihdrView.setUint32(4, L.cardH, false);
  ihdr[8] = 8; // bitDepth = 8
  ihdr[9] = 3; // colorType = 3 (8-bit Indexed Palette)
  writeChunk([0x49, 0x48, 0x44, 0x52], ihdr);
  writeChunk([0x50, 0x4c, 0x54, 0x45], plteBytes);
  writeChunk([0x49, 0x44, 0x41, 0x54], idatData);
  writeChunk([0x49, 0x45, 0x4e, 0x44], new Uint8Array(0));

  return png;
}

/**
 * Renders 100% Native In-Process PNG (supports both framed Napas247 + Bank Logo card and plain 1-bit QR).
 */
export async function renderQrPng(contentOrMatrix, options = {}) {
  const matrix = typeof contentOrMatrix === "string"
    ? createQrMatrix(contentOrMatrix, options.ecl || "M")
    : contentOrMatrix;

  if ((options.napasLogo && options.bankLogo) || options.infoDetails) {
    return renderFramedFooterPng(matrix, options);
  }

  const targetSize = assertValidRenderSize(
    options.size !== undefined ? options.size : options.width,
    MAX_PNG_RENDER_SIZE
  );
  const minQuietModules = options.padding !== undefined ? Math.max(1, Number(options.padding)) : 4;
  const fgRgb = parseHexRgb(options.color, [0, 0, 0]);
  const bgRgb = parseHexRgb(options.background, [255, 255, 255]);

  const n = matrix.size;
  const modules = matrix.modules;

  // Ensure every module is an exact integer square of pixels, centered with symmetric quiet zone
  const modulePx = Math.max(1, Math.floor(targetSize / (n + minQuietModules * 2)));
  const imgSize = Math.max(targetSize, (n + minQuietModules * 2) * modulePx);
  const qrSpanPx = n * modulePx;
  const marginPx = Math.floor((imgSize - qrSpanPx) / 2);

  const rowBytes = (imgSize + 7) >>> 3;
  const stride = 1 + rowBytes;
  const raw = new Uint8Array(imgSize * stride); // Zero-initialized (0 = palette index 0 = background)

  // Top quiet zone: row 0 uses Filter 0 (None, already 0), rows 1..marginPx-1 use Filter 2 (Up, diff = 0)
  for (let y = 1; y < marginPx; y++) {
    raw[y * stride] = 2;
  }

  // QR matrix rows: pack bits once per module row, repeat vertically via Filter 2 (Up)
  const packedRow = new Uint8Array(rowBytes);
  for (let r = 0; r < n; r++) {
    packedRow.fill(0);
    const rowOff = r * n;
    for (let c = 0; c < n; c++) {
      if (modules[rowOff + c]) {
        const startX = marginPx + c * modulePx;
        const endX = startX + modulePx;
        for (let x = startX; x < endX; x++) {
          packedRow[x >>> 3] |= 0x80 >>> (x & 7);
        }
      }
    }

    const firstY = marginPx + r * modulePx;
    const firstOff = firstY * stride;
    raw[firstOff] = 0; // Filter 0 (None) on first scanline of module row
    raw.set(packedRow, firstOff + 1);

    // Remaining modulePx - 1 scanlines are identical to line above -> Filter 2 (Up) + all 0x00!
    for (let dy = 1; dy < modulePx; dy++) {
      raw[(firstY + dy) * stride] = 2;
    }
  }

  // Bottom quiet zone: first line after QR uses Filter 0 (all 0s), rest use Filter 2 (Up, diff = 0)
  const bottomStart = marginPx + qrSpanPx;
  if (bottomStart < imgSize) {
    raw[bottomStart * stride] = 0;
    for (let y = bottomStart + 1; y < imgSize; y++) {
      raw[y * stride] = 2;
    }
  }

  const idatData = await compressZlib(raw);

  // Assemble PNG chunks: Signature (8) + IHDR (25) + PLTE (18) + IDAT (12 + len) + IEND (12)
  const png = new Uint8Array(8 + 25 + 18 + 12 + idatData.length + 12);
  const view = new DataView(png.buffer);

  // PNG Signature
  png.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0);
  let pos = 8;

  const writeChunk = (typeChars, data) => {
    view.setUint32(pos, data.length, false);
    png.set(typeChars, pos + 4);
    if (data.length > 0) png.set(data, pos + 8);
    const crc = crc32Png(typeChars, data);
    view.setUint32(pos + 8 + data.length, crc, false);
    pos += 12 + data.length;
  };

  // IHDR: width, height, bitDepth=1, colorType=3 (Indexed), compression=0, filter=0, interlace=0
  const ihdr = new Uint8Array(13);
  const ihdrView = new DataView(ihdr.buffer);
  ihdrView.setUint32(0, imgSize, false);
  ihdrView.setUint32(4, imgSize, false);
  ihdr[8] = 1;
  ihdr[9] = 3;
  writeChunk([0x49, 0x48, 0x44, 0x52], ihdr); // "IHDR"

  // PLTE: Index 0 = Background, Index 1 = Foreground
  const plte = new Uint8Array([bgRgb[0], bgRgb[1], bgRgb[2], fgRgb[0], fgRgb[1], fgRgb[2]]);
  writeChunk([0x50, 0x4c, 0x54, 0x45], plte); // "PLTE"

  // IDAT
  writeChunk([0x49, 0x44, 0x41, 0x54], idatData); // "IDAT"

  // IEND
  writeChunk([0x49, 0x45, 0x4e, 0x44], new Uint8Array(0)); // "IEND"

  return png;
}

/**
 * Backward-compatible QRCode class wrapper
 */
export default class QRCode {
  constructor(options) {
    const opts = typeof options === "string" ? { content: options } : { ...(options || {}) };
    this.options = {
      padding: 4,
      width: 360,
      height: 360,
      color: "#000000",
      background: "#ffffff",
      ecl: "M",
      ...opts
    };
    this.matrix = createQrMatrix(this.options.content, this.options.ecl);
  }

  svg() {
    return renderQrSvg(this.matrix, this.options);
  }

  png() {
    return renderQrPng(this.matrix, this.options);
  }
}

function sanitizeEscposAscii(str) {
  return String(str || "")
    .replace(/[^\x20-\x7E]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

function wrapEscposLine(text, cols) {
  const clean = sanitizeEscposAscii(text);
  if (!clean) return [];
  const lines = [];
  let cur = "";
  for (const word of clean.split(" ")) {
    if (word.length > cols) {
      if (cur) {
        lines.push(cur);
        cur = "";
      }
      for (let i = 0; i < word.length; i += cols) {
        lines.push(word.slice(i, i + cols));
      }
    } else if (!cur) {
      cur = word;
    } else if (cur.length + 1 + word.length <= cols) {
      cur += " " + word;
    } else {
      lines.push(cur);
      cur = word;
    }
  }
  if (cur) lines.push(cur);
  return lines;
}

/**
 * Renders ESC/POS binary thermal receipt stream with Raster Bit Image (GS v 0)
 * for 58mm (384 dots / 32 cols) or 80mm (576 dots / 48 cols) POS printers.
 */
export function renderQrEscpos(contentOrMatrix, options = {}) {
  const matrix = typeof contentOrMatrix === "string"
    ? createQrMatrix(contentOrMatrix, options.ecl || "M")
    : contentOrMatrix;

  const paper = options.paper === 58 ? 58 : 80;
  const cut = options.cut !== false;
  const maxDots = paper === 58 ? 384 : 576;
  const cols = paper === 58 ? 32 : 48;
  const targetQrBox = paper === 58 ? 264 : 384;
  const xBytes = maxDots >>> 3;

  const n = matrix.size;
  const modulePx = Math.max(1, Math.floor(targetQrBox / n));
  const qrPx = n * modulePx;
  const xOff = Math.floor(Math.max(0, maxDots - qrPx) / 2);
  const quietY = 8;
  const rasterH = qrPx + quietY * 2;

  const chunks = [];
  const enc = new TextEncoder();
  const pushTextLines = (rawLines) => {
    for (const ln of rawLines) {
      chunks.push(enc.encode(ln + "\n"));
    }
  };

  // ESC @ (Initialize), ESC a 1 (Center), ESC E 1 (Bold ON)
  chunks.push(new Uint8Array([0x1b, 0x40, 0x1b, 0x61, 0x01, 0x1b, 0x45, 0x01]));
  const header = options.store && String(options.store).trim()
    ? sanitizeEscposAscii(options.store).toUpperCase()
    : "THANH TOAN CHUYEN KHOAN";
  pushTextLines(wrapEscposLine(header, cols));
  // ESC E 0 (Bold OFF) + divider
  chunks.push(new Uint8Array([0x1b, 0x45, 0x00]));
  chunks.push(enc.encode("-".repeat(cols) + "\n"));

  // GS v 0 raster bitmap
  const raster = new Uint8Array(8 + rasterH * xBytes);
  raster[0] = 0x1d;
  raster[1] = 0x76;
  raster[2] = 0x30;
  raster[3] = 0x00;
  raster[4] = xBytes & 0xff;
  raster[5] = (xBytes >>> 8) & 0xff;
  raster[6] = rasterH & 0xff;
  raster[7] = (rasterH >>> 8) & 0xff;

  const rowBuf = new Uint8Array(xBytes);
  let dstOff = 8 + quietY * xBytes;
  for (let mr = 0; mr < n; mr++) {
    rowBuf.fill(0);
    const modOff = mr * n;
    for (let mc = 0; mc < n; mc++) {
      if (matrix.modules[modOff + mc]) {
        const pxStart = xOff + mc * modulePx;
        const pxEnd = Math.min(maxDots, pxStart + modulePx);
        for (let x = pxStart; x < pxEnd; x++) {
          rowBuf[x >>> 3] |= 0x80 >>> (x & 7);
        }
      }
    }
    for (let dy = 0; dy < modulePx; dy++) {
      raster.set(rowBuf, dstOff);
      dstOff += xBytes;
    }
  }
  chunks.push(raster);
  chunks.push(new Uint8Array([0x0a]));

  // ESC a 0 (Left align) for payment details
  chunks.push(new Uint8Array([0x1b, 0x61, 0x00]));
  const infoLines = [];
  if (options.bankShort) infoLines.push(`Ngan hang: ${options.bankShort}`);
  if (options.accountName) infoLines.push(`Chu TK: ${options.accountName}`);
  if (options.accountNo) infoLines.push(`${options.accountLabel || "So TK: "}${options.accountNo}`);
  if (options.amountText) infoLines.push(`So tien: ${options.amountText}`);
  if (options.description) infoLines.push(`Noi dung: ${options.description}`);
  for (const rawLine of infoLines) {
    pushTextLines(wrapEscposLine(rawLine, cols));
  }

  chunks.push(enc.encode("-".repeat(cols) + "\n"));
  // ESC a 1 (Center) + footer + ESC d 3
  chunks.push(new Uint8Array([0x1b, 0x61, 0x01]));
  chunks.push(enc.encode("Powered by ViQR\n"));
  chunks.push(new Uint8Array([0x1b, 0x64, 0x03]));
  if (cut) {
    chunks.push(new Uint8Array([0x1d, 0x56, 0x42, 0x00]));
  }

  let totalLen = 0;
  for (const c of chunks) totalLen += c.length;
  const out = new Uint8Array(totalLen);
  let pos = 0;
  for (const c of chunks) {
    out.set(c, pos);
    pos += c.length;
  }
  return out;
}
