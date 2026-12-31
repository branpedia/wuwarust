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
  const fields = [['atk', 'ATK karakter'], ['weapon', 'ATK senjata'], ['pct', 'Bonus ATK %'], ['flat', 'ATK tambahan'], ['rate', 'Crit. Rate %'], ['dmg', 'Crit. DMG %']];
  const inputs = {};
  const title = el('h2', { textContent: 'Pilih karakter' });
  const result = el('div', { className: 'prop' });
  const num = k => Number(inputs[k].value) || 0;
  const calc = () => {
    const atk = (num('atk') + num('weapon')) * (1 + num('pct') / 100) + num('flat');
    const avg = atk * (1 + Math.min(num('rate'), 100) / 100 * (num('dmg') / 100 - 1));
    result.textContent = `Total ATK ${Math.round(atk)}, rata-rata dengan crit ${Math.round(avg)}`;
  };
  const form = el('div', { className: 'calc', hidden: true }, ...fields.map(([k, label]) => {
    inputs[k] = el('input', { type: 'number', min: 0, step: 'any', oninput: calc });
    return el('label', {}, label, inputs[k]);
  }), result);
  const pick = async (href, name) => {
    title.textContent = `Memuat ${name}...`;
    title.scrollIntoView();
    const stats = {};
    let note = '';
    try {
      const doc = await load(href);
      doc.querySelectorAll('.stats .item').forEach(i => {
        const key = i.querySelector('.text')?.textContent.trim();
        if (key && !(key in stats)) stats[key] = parseFloat(i.querySelector('.value')?.textContent);
      });
      if (!stats.ATK) note = ' (stat tidak ditemukan, isi manual)';
    } catch {
      note = ' (gagal memuat, isi manual)';
    }
    title.textContent = name + note;
    Object.assign(inputs.atk, { value: stats.ATK || 0 });
    inputs.weapon.value = inputs.pct.value = inputs.flat.value = 0;
    inputs.rate.value = stats['Crit. Rate'] || 5;
    inputs.dmg.value = stats['Crit. DMG'] || 150;
    form.hidden = false;
    calc();
  };
  load('/characters').then(doc => {
    const grid = doc.querySelector('.cha-grid');
    if (!grid) throw new Error('kosong');
    grid.querySelectorAll('a').forEach(a => {
      a.onclick = e => {
        e.preventDefault();
        pick(a.getAttribute('href'), a.querySelector('.name')?.textContent || '');
      };
    });
    box.textContent = '';
    box.append(title, form, grid);
  }).catch(() => { box.textContent = 'Daftar karakter gagal dimuat. Coba muat ulang halaman.'; });
}
