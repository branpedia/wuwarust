const page = location.pathname.split('/')[1];
const el = (tag, props, ...kids) => {
  const n = Object.assign(document.createElement(tag), props);
  n.append(...kids);
  return n;
};

if (page === 'map') {
  const box = document.getElementById('map');
  const base = 'https://cdnjs.cloudflare.com/ajax/libs/leaflet/1.9.4/';
  document.head.append(el('link', { rel: 'stylesheet', href: base + 'leaflet.min.css' }));
  document.body.append(el('script', {
    src: base + 'leaflet.min.js',
    onload: () => {
      box.textContent = '';
      const map = L.map(box, { minZoom: 1, maxZoom: 5 }).setView([0, 0], 2);
      L.tileLayer('https://wuthering.gg/tethys-tiles/{z}/{x}/{y}.png', { noWrap: true, maxNativeZoom: 3, attribution: 'wuthering.gg' }).addTo(map);
    },
    onerror: () => { box.textContent = 'Peta gagal dimuat. Coba muat ulang halaman.'; }
  }));
}

if (page === 'codes') {
  document.querySelectorAll('tr').forEach(row => {
    const cell = row.querySelector('td');
    if (!cell) return;
    const code = cell.textContent.trim();
    const expired = /expired|kedaluwarsa/i.test(row.className + ' ' + row.innerHTML);
    row.querySelectorAll('.kd').forEach(n => n.remove());
    const badge = el('span', { className: expired ? 'badge-off' : 'badge-on', textContent: expired ? 'Kedaluwarsa' : 'Aktif' });
    const copy = el('button', { type: 'button', className: 'copy', textContent: 'Salin' });
    copy.onclick = async () => {
      try {
        await navigator.clipboard.writeText(code);
        copy.textContent = 'Tersalin';
      } catch {
        copy.textContent = 'Gagal';
      }
      setTimeout(() => { copy.textContent = 'Salin'; }, 1500);
    };
    cell.append(el('div', { className: 'actions' }, badge, ...(expired ? [] : [copy])));
  });
}

if (page === 'builder') {
  const box = document.getElementById('builder');
  const load = async url => {
    const res = await fetch(url);
    if (!res.ok) throw new Error(res.status);
    return new DOMParser().parseFromString(await res.text(), 'text/html');
  };
  const curve = (lv, low) => {
    if (low !== undefined) return low + (1 - low) * (lv - 1) / 89;
    return lv <= 39 ? 0.08 + (lv - 1) / 38 * 0.3095 : 0.3895 + (lv - 39) / 51 * 0.6105;
  };
  const slider = onChange => {
    const range = el('input', { type: 'range', min: 1, max: 90, value: 90 });
    const out = el('b', { textContent: '90' });
    const set = v => {
      range.value = v;
      out.textContent = range.value;
      onChange();
    };
    range.oninput = () => set(range.value);
    const step = (text, d) => el('button', { type: 'button', textContent: text, ariaLabel: d < 0 ? 'Turunkan level' : 'Naikkan level', onclick: () => set(Number(range.value) + d) });
    const node = el('div', { className: 'lvl' }, el('div', {}, 'Level ', out), step('−', -1), range, step('+', 1));
    return { node, set, value: () => Number(range.value) };
  };
  const view = el('div', {}, el('h2', { textContent: 'Pilih karakter' }));
  const pick = async (href, name, portrait) => {
    view.replaceChildren(el('h2', { textContent: `Memuat ${name}...` }));
    view.scrollIntoView();
    let doc;
    try {
      doc = await load(href);
    } catch {
      view.replaceChildren(el('h2', { textContent: `${name} gagal dimuat, coba lagi` }));
      return;
    }
    const read = i => [i.querySelector('.text')?.textContent.trim(), i.querySelector('.value')?.textContent.trim() || ''];
    const base = {};
    doc.querySelectorAll('.stats .item').forEach(i => {
      if (i.closest('.weapon-info')) return;
      const [key, value] = read(i);
      if (key && !(key in base)) base[key] = parseFloat(value);
    });
    if (!base.ATK) {
      view.replaceChildren(el('h2', { textContent: `Stat ${name} belum tersedia` }));
      return;
    }
    const weapon = doc.querySelector('.weapon-info');
    const wstats = weapon ? [...weapon.querySelectorAll('.stats .item')].map(read) : [];
    const list = el('div', { className: 'stats' });
    const wlist = el('div', { className: 'stats' });
    const row = (k, v) => el('div', { className: 'item' }, el('div', { className: 'text', textContent: k }), el('div', { className: 'value', textContent: v }));
    let charLv, weaponLv;
    const update = () => {
      if (!charLv || !weaponLv) return;
      const c = curve(charLv.value());
      const total = { HP: (base.HP || 0) * c, ATK: base.ATK * c, DEF: (base.DEF || 0) * c, 'Crit. Rate': base['Crit. Rate'] || 5, 'Crit. DMG': base['Crit. DMG'] || 150, 'Energy Regen': base['Energy Regen'] || 100 };
      const bonus = {};
      wlist.replaceChildren(...wstats.map(([key, value], n) => {
        const percent = value.includes('%');
        const num = parseFloat(value) * (n === 0 ? curve(weaponLv.value()) : curve(weaponLv.value(), 0.22));
        if (n === 0) total.ATK += num;
        else if (percent && ['HP', 'ATK', 'DEF'].includes(key.replace('%', ''))) bonus[key.replace('%', '')] = num;
        else if (key in total) total[key] += num;
        return row(key, percent ? num.toFixed(1) + '%' : Math.floor(num));
      }));
      for (const k in bonus) total[k] *= 1 + bonus[k] / 100;
      list.replaceChildren(...Object.entries(total).map(([k, v], n) => row(k, n < 3 ? Math.floor(v) : v.toFixed(1) + '%')));
    };
    charLv = slider(update);
    weaponLv = slider(update);
    const parts = [el('div', { className: 'prop' }, ...(portrait ? [portrait.cloneNode()] : []), el('h3', { textContent: name })), charLv.node, list];
    if (weapon) {
      const img = [...weapon.querySelectorAll('img')].find(i => !i.closest('.swap'));
      parts.push(el('div', { className: 'weapon-info' }, el('h3', { textContent: weapon.querySelector('.name')?.textContent || 'Senjata' }), ...(img ? [img.cloneNode()] : []), weaponLv.node, wlist));
    }
    view.replaceChildren(...parts);
    update();
  };
  load('/characters').then(doc => {
    const grid = doc.querySelector('.cha-grid');
    if (!grid) throw new Error('kosong');
    grid.querySelectorAll('a').forEach(a => {
      a.onclick = e => {
        e.preventDefault();
        pick(a.getAttribute('href'), a.querySelector('.name')?.textContent || '', a.querySelector('.portrait img'));
      };
    });
    box.replaceChildren(view, grid);
  }).catch(() => { box.textContent = 'Daftar karakter gagal dimuat. Coba muat ulang halaman.'; });
}
