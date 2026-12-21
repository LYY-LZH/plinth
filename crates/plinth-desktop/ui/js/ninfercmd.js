// Pure NInfer command-line helpers shared by the Parameters preview. The device binding mirrors
// `ninfer::device_binding`: raw hardware-list indices become CUDA ordinals within the NVIDIA cards,
// and a build that documents neither `--device` nor `--devices` is bound with CUDA visibility.

export function ninferDeviceBinding(selected, gpus, caps) {
  const args = [], env = [];
  const cards = Array.isArray(selected)
    ? [...new Set(selected.map(Number).filter(Number.isFinite))].sort((a, b) => a - b)
    : [];
  if (!cards.length) return { args, env };
  const byIndex = new Map((gpus || []).map((g, i) => [Number.isInteger(g?.engine_index) ? g.engine_index : i, g]));
  const valid = cards.filter((n) => byIndex.has(n));
  if (!valid.length) return { args, env };
  const nvidia = [...byIndex.entries()]
    .filter(([, g]) => String(g?.vendor || '').toLowerCase() === 'nvidia')
    .sort((a, b) => a[0] - b[0])
    .map(([n]) => n);
  // Like ninfer::device_binding, an explicitly selected list that names a missing or non-NVIDIA
  // card is reported as unknown instead of being collapsed onto the usable subset.
  const ordinals = valid.map((n) => nvidia.indexOf(n));
  if (ordinals.some((i) => i < 0)) return { args, env };
  const hasFlag = (flag, legacy) => caps
    ? caps.probed === true && (Array.isArray(caps.flags) ? caps.flags : []).includes(flag)
    : legacy;
  const order = ['CUDA_DEVICE_ORDER', 'PCI_BUS_ID'];
  if (ordinals.length === 1) {
    if (hasFlag('--device', true)) {
      args.push('--device', String(ordinals[0]));
      env.push(order);
    } else if (caps) {
      env.push(order, ['CUDA_VISIBLE_DEVICES', String(ordinals[0])]);
    } else {
      args.push('--device', String(cards[0]));
    }
  } else if (hasFlag('--devices', false)) {
    args.push('--devices', ordinals.join(','));
    env.push(order);
  } else if (caps) {
    env.push(order, ['CUDA_VISIBLE_DEVICES', ordinals.join(',')]);
  } else {
    args.push('--device', String(cards[0]));
  }
  return { args, env };
}

export function ninferRingEnv(caps, ringActive, window, retrieve) {
  const env = [];
  if (!caps || !caps.kvmem_ring) return env;
  if (caps.host_pageable) env.push(['NINFER_HOST_PAGEABLE', '1']);
  if (caps.host_backed_reuse) env.push(['NINFER_KV_REUSE_HOSTBACKED', '1']);
  if (caps.ternary_fast) env.push(['NINFER_TERNARY_PTQ1_FAST', '1']);
  if (ringActive) {
    env.push(['NINFER_KV_WINDOW', String(window)]);
    if (retrieve != null) env.push(['NINFER_KV_RETRIEVE', String(retrieve)]);
    env.push(['NINFER_KV_RING', '1']);
  }
  return env;
}

/** The launch environment written ahead of the executable for the shell the person copies into. */
export function shellEnvPrefix(env, windows) {
  if (!env?.length) return '';
  const sorted = [...env].sort(([a], [b]) => a.localeCompare(b));
  return windows
    ? sorted.map(([k, v]) => `set "${k}=${v}" && `).join('')
    : sorted.map(([k, v]) => `${k}=${v} `).join('');
}