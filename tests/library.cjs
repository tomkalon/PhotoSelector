// Test biblioteki na zmyślonych danych, bez dostępu do zdjęć. Wymaga Node.js, Playwright i Chrome.
const { chromium } = require('playwright');
const { runParts, tellsAll, WAIT } = require('./parts.cjs');
const assert = require('node:assert/strict');
const { pathToFileURL } = require('node:url');
const path = require('node:path');

const ROOT = 'C:\\Zdjęcia';
/** Atrapa programu: działa w przeglądarce, więc nie korzysta z niczego spoza siebie. */
function fake({ kind }) {
  const ROOT = 'C:\\Zdjęcia', DISK = 'E:\\Archiwum';
  const plan = [['Wesele\\Ania i Marek', '2026-07-18', 340, .4, 0], ['Rodzina\\Urodziny Zosi', '2026-07-04', 96, 1, 1], ['Wyjazdy\\Bieszczady', '2026-06-12', 410, 0, 0], ['Wyjazdy\\Gdańsk nocą', '2026-05-30', 74, .7, 1],
    ['Koncert w parku', '2026-05-09', 210, .2, 0], ['Rodzina\\Wielkanoc', '2026-04-05', 58, 1, 0], ['Zima w mieście i bardzo długa nazwa folderu, która się nie mieści', '2025-12-20', 120, 0, 0], ['Portrety', '2025-11-08', 40, .5, 1]];
  const sessions = [], shots = [], cams = ['X-S20', 'NIKON Z5_2', ''], lenses = ['XF35mmF1.4 R', 'NIKKOR Z 40mm f/2', ''];
  const places = kind === 'empty' ? [] : [{ path: ROOT, offline: false }];
  if (kind === 'offline') places.push({ path: DISK, offline: true });
  const fill = (root, place, date, n, done, star) => {
    const s = sessions.length, t = Date.parse(date + 'T14:00:00Z') / 1000;
    sessions.push({ id: 100000 + s, root, place, star: !!star, opened: s === 0 ? 50 : s === 3 ? 40 : 0 });
    for (let i = 0; i < n; i++) {
      const id = shots.length + 1, m = i < n * done ? ['keep', 'drop', 'drop', 'edit', 'keep'][i % 5] : null;
      shots.push([id, 'DSCF' + (1000 + i), s, t + i * 40, i % 4 === 2 ? 2 / 3 : 1.5, s % 3 === 1 ? 1 : 0, s % 3 === 1 ? 1 : 0, m, i % 17 === 3, i % 3 ? 40 + i * 7 % 60 : null, 4e7, 3, 3e7]);
    }
  };
  if (kind === 'many') for (let i = 0; i < 300; i++) fill(`${ROOT}\\Rok ${2016 + i % 10}\\Sesja ${i + 1}`, 0, `${2016 + i % 10}-${String(1 + i % 12).padStart(2, '0')}-10`, 100, i % 3 / 2, i % 40 === 0);
  else if (kind !== 'empty' && kind !== 'loading') plan.forEach(([n, ...x]) => fill(ROOT + '\\' + n, 0, ...x));
  if (kind === 'offline') fill(DISK + '\\Stare lata', 1, '2024-08-01', 60, .3, 0);
  let main = null, rev = 1, moved = null, job = null, scan = null, turn = 0, open = null;
  Object.assign(window, { calls: [], T: { sessions, shots, places, bump: () => rev++, job: j => job = j, scan: s => scan = s, moved: m => moved = m } });
  if (kind === 'loading') { places.length = 0; places.push({ path: ROOT, offline: false }); scan = [340, 1200]; }
  const rel = i => ({ rel: 'JPG\\' + shots[i][1] + '.JPG', size: 1e7 });
  // aparat: 120 nowych zdjęć z dwóch dni i 96 z sesji „Urodziny Zosi”
  const card = [], stamp = t => new Date(t * 1000).toISOString().slice(0, 19).replace(/[-:]/g, '');
  const shoot = (from, n, t) => { for (let i = n - 1; i >= 0; i--) card.push({ handle: 5000 - card.length * 2, name: `DSCF${from + i}.JPG`, taken: stamp(t + i * 40), raw: i % 20 === 5 ? null : 4999 - card.length * 2 }); };
  shoot(8046, 74, Date.parse('2026-12-24T17:00:00Z') / 1000); shoot(8000, 46, Date.parse('2026-12-23T12:00:00Z') / 1000); shoot(1000, 96, Date.parse('2026-07-04T14:00:00Z') / 1000);
  const K = window.K = { phase: 'off', name: '', cams: [], error: null, link: 0, seen: 0, queue: null, trip: null, card, gone: [], now: 0, want: [] };
  const PH = window.PH = { on: false, qr: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29" role="img" aria-label="Kod QR"><path d="${Array.from({ length: 841 }, (_, i) => i * 7919 % 13 < 6 ? `M${i % 29} ${Math.floor(i / 29)}h1v1h-1z` : '').join('')}"/></svg>`, at: '192.168.1.20:8642', code: null, to: null, trip: null };
  const queueView = () => { const q = K.queue, done = [0, 0], total = [0, 0]; let last = null; q.tasks.forEach((t, n) => { total[+t.raw]++; if (t.state === 'done') { done[+t.raw]++; if (!t.raw) last = n; } }); const at = Math.max(0, q.tasks.findIndex(t => t.state === 'wait')), from = Math.max(0, Math.min(at - 2, q.tasks.length - 8));
    return { serial: q.serial, run: q.run, done, total, now: [3e6, 16e6], bytes: (done[0] * 16 + done[1] * 28) * 1e6, secs: (done[0] * 16 + done[1] * 28) / 12, quiet: q.quiet ?? 0, failed: q.failed, error: q.error, last, tape: q.tasks.slice(from, from + 8).map((t, i) => [from + i, t.name, t.photo, t.state, q.run !== 'done' && from + i === at && t.state === 'wait']) }; };
  const AIF = window.AIF = { state: { dir: 'C:\\Users\\ja\\PhotoSelector\\ai', log: 'C:\\Users\\ja\\PhotoSelector\\ai', own: false, setup: { five: 20, week: 10, model: 'haiku', effort: 'medium', eye: 'world' } }, jobs: [], rows: {}, lesson: {}, notes: [] };
  window.__TAURI__ = { core: { invoke: async (method, args) => {
    window.calls.push({ method, args });
    if (window.failNext === method) { window.failNext = null; throw new Error('test błędu ' + method); }
    switch (method) {
      case 'initial': return null;
      case 'version': return '0.3.0';
      case 'library': if (!(Number.isInteger(args.rev) && args.rev >= 0)) throw 'zły numer listy: ' + args.rev; return JSON.parse(JSON.stringify({ rev, stamp: 7, data: args.rev !== rev ? { places, main, sessions, cams, lenses, shots: shots.filter(Boolean), errors: [] } : null, scan, refreshing: !!scan, job, moved, restorable: !!window.bin }));
      case 'pick': return window.picked ?? null;
      case 'library_add': { const { path } = args, r = { added: false, path, within: null, other: window.strange ?? null, ...window.inside }; if (r.within || places.some(p => p.path === path)) return r; places.push({ path: args.path, offline: false }); fill(args.path + '\\Nowa', places.length - 1, '2026-08-01', 12, 0, 0); rev++; return { ...r, added: true }; }
      case 'library_remove': { places.splice(places.findIndex(p => p.path === args.path), 1); if (!places.length) { sessions.length = shots.length = 0; } rev++; return; }
      case 'library_main': main = args.path; if (main && !places.some(p => (main + '\\').startsWith(p.path + '\\'))) places.push({ path: main, offline: false }); rev++; return;
      case 'library_originals': return { crowded: !!window.binFull, rows: window.originals ?? [] };
      case 'library_purge_originals': return { moved: args.picks.map(p => p.id + '.jpg'), failed: window.unready ? ['c: gotowy plik nie zapisał się poprawnie, więc oryginał został.'] : [], warnings: [] };
      case 'library_purge_raws': { const own = args.ids.map(id => shots[id - 1]); if (own.some(x => !x[12] || x[7] === 'edit')) throw 'Lista zmieniła się w międzyczasie. Niczego nie usunięto.'; window.bin = own.map(x => [x, [...x]]); own.forEach(x => { x[10] -= x[12]; x[11] = 1; x[12] = 0; }); window.binned = own.length; rev++; return { moved: own.map(x => x[1]), failed: [], warnings: [] }; }
      case 'backup_save': return window.target ?? null;
      case 'backup_open': return window.savedCopy ?? null;
      case 'backup_load': return { settings: { settings: '{"level":2,"show":"all"}', library: '{"layout":"wall"}' }, before: 'C:\\Dane\\backup\\przed.json' };
      case 'library_heart': shots[args.id - 1][8] = args.on; return;
      case 'clip_holes': return args.ids.slice(0, 1);
      case 'clip_copy': return { count: args.ids.length, bytes: 3e6, failed: 0, error: null };
      case 'clip_save': if (window.nameTaken) throw 'W tym folderze jest już plik ppt44_1.jpg. Podaj inną nazwę albo wybierz inny folder.'; return { count: args.ids.length, bytes: 3e6, failed: 0, error: null };
      case 'library_cover': sessions[shots[args.id - 1][2]].chosen = args.on ? args.id : null; rev++; return;
      case 'session_cover': sessions[open].chosen = args.on ? shots.filter(x => x[2] === open)[args.id][0] : null; rev++; return;
      case 'library_star': sessions.find(s => s.id === args.id).star = args.on; return;
      case 'library_shot': { const x = shots[args.id - 1]; return { session: sessions[x[2]].root, shot: { id: 0, name: x[1], jpg: rel(args.id - 1), raw: { rel: 'RAW\\' + x[1] + '.RAF', size: 3e7 }, settings: { focal: 35, aperture: 1.4, exposure: .004, iso: 400 } } }; }
      case 'library_adopt': { const n = moved.shots; moved = null; rev++; return n; }
      case 'library_forget': moved = null; return;
      case 'library_purge': { const own = args.ids.map(id => shots[id - 1]); if (own.some(x => x[7] !== 'drop')) throw 'Lista zmieniła się w międzyczasie. Niczego nie zmieniono.'; window.bin = own.map(x => [x, [...x]]); own.forEach(x => { x[7] = null; x[2] = 0; x[11] = 0; }); window.gone = own; for (const x of own) shots[x[0] - 1] = null; rev++; return { moved: own.flatMap(() => args.raw ? ['a.jpg', 'a.raf'] : ['a.jpg']), failed: [], warnings: [] }; }
      case 'library_session': case 'library_purge_session': {
        const at = sessions.findIndex(s => s.id === args.id), own = shots.filter(x => x && x[2] === at); if (at < 0) throw 'Nie ma już tej sesji';
        const count = m => own.filter(x => x[7] === m).length, w = { shots: own.length, files: own.length * 2, size: own.reduce((n, x) => n + x[10], 0), keep: count('keep'), edit: count('edit'), fav: own.filter(x => x[8]).length, others: 0, inner: 0, folder: true, crowded: false, ...window.whole };
        if (method === 'library_session') return w;
        if (args.files !== w.files || args.size !== w.size) throw 'Sesja zmieniła się w międzyczasie. Niczego nie usunięto.';
        window.bin = own.map(x => [x, [...x]]); window.binned = w.files; for (const x of own) shots[x[0] - 1] = null; rev++;
        return { moved: own.flatMap(() => ['a.jpg', 'a.raf']), failed: [], warnings: [] };
      }
      case 'library_restore': { for (const [, old] of window.bin) shots[old[0] - 1] = old; const n = window.binned ?? window.bin.length * 2; window.bin = window.binned = null; rev++; return [n, null]; }
      case 'library_undrop': args.ids.forEach(id => shots[id - 1][7] = null); rev++; return;
      case 'outside_list': return (window.spots ?? []).map(path => ({ path, here: !path.startsWith('E:') }));
      case 'outside_pick': if (window.chosen) window.spots = [window.chosen, ...(window.spots ?? []).filter(p => p !== window.chosen)]; return window.chosen ?? null;
      case 'transfer_show': return 1;
      case 'transfer_check': { if (args.order.name === 'Portrety') throw 'Taki folder już tu jest. Wybierz go w zakładce „Istniejący folder”.'; const skip = args.order.target == null ? 0 : args.order.ids.filter(id => sessions[shots[id - 1][2]].id === args.order.target).length; return { go: args.order.ids.length - skip, skip, need: args.order.move ? 0 : 4e7 * args.order.ids.length, free: 5e11 }; }
      case 'transfer': {
        const o = args.order, total = o.ids.length; let to = o.target;
        if (o.outside) { job = { name: o.place.split('\\').pop(), move: false, undo: false, done: total, total, ended: true, stopped: false, failed: 0, error: null, to: null, can_undo: true }; return; }
        if (to == null) { sessions.push({ id: to = 200000 + sessions.length, root: o.place + '\\' + o.name, place: 0, star: false, opened: 0 }); }
        const at = sessions.findIndex(s => s.id === to);
        job = { name: o.name || 'folder', move: o.move, undo: false, done: 0, total, ended: false, stopped: false, failed: 0, error: null, to, can_undo: false };
        const old = o.ids.map(id => shots[id - 1][2]);
        window.finish = () => { o.ids.forEach(id => { shots[id - 1][2] = at; }); rev++; job = { ...job, done: total, ended: true, can_undo: true }; window.back = () => o.ids.forEach((id, i) => { shots[id - 1][2] = old[i]; }); };
        return;
      }
      case 'transfer_undo': window.back(); rev++; job = { ...job, undo: true, ended: true, can_undo: false }; return;
      case 'transfer_close': job = null; return;
      case 'camera': { K.want = args.want; const from = args.link === K.link ? args.from : 0; return JSON.parse(JSON.stringify({ phase: K.phase, name: K.name, cams: K.cams, code: K.code ?? null, saved: !!K.saved, error: K.error, link: K.link, total: K.link ? card.length : 0, seen: K.seen, photos: card.slice(from, K.seen), ready: args.want, queue: K.queue && queueView(), trip: K.trip, gone: args.link === K.link ? [] : K.gone })); }
      case 'camera_makes': {
        const step = (name, ...during) => ({ name, during });
        return [
          { id: 'fujifilm', name: 'Fujifilm', about: 'Sprawdzony X-S20, inne modele do wypróbowania', ready: true, consent: 'Jeśli aparat zapyta o połączenie, potwierdź przyciskiem MENU/OK.', ways: [
            { id: 'bluetooth', name: 'Bluetooth i Wi-Fi', before: 'Włącz aparat i zamknij aplikację Fujifilm na telefonie. Na czas pobierania komputer przejdzie na Wi-Fi aparatu, więc internet może nie działać. Potem wróci do Twojej sieci.', act: 'Połącz przez Bluetooth', names: false, locked: false, moves: true, steps: [step('Bluetooth', 'search', 'choose', 'bluetooth'), step('Wi-Fi aparatu', 'wifi'), step('Zgoda aparatu', 'consent'), step('Lista zdjęć', 'list')] }] },
          { id: 'nikon', name: 'Nikon', about: 'Sprawdzony Z5II, inne modele do wypróbowania', ready: true, consent: 'Jeśli aparat o coś zapyta, potwierdź przyciskiem OK.', ways: [
            { id: 'home', name: 'Domowa sieć', before: 'W aparacie: Menu sieciowe, Połącz z komputerem. Wybierz tę samą sieć, w której jest komputer, najlepiej 5 GHz. Internet działa cały czas.', act: 'Znajdź aparat', names: true, locked: false, moves: false, steps: [step('Szukanie', 'search', 'choose'), step('Połączenie', 'join', 'pair'), step('Lista zdjęć', 'list')] },
            { id: 'direct', name: 'Wi-Fi aparatu', before: 'W aparacie: Menu sieciowe, Połącz z urz. intelig., Połączenie Wi-Fi. Na czas pobierania internet może nie działać, a potem komputer wróci do Twojej sieci.', act: 'Pokaż sieci', names: false, locked: true, moves: true, steps: [step('Sieć aparatu', 'search', 'network', 'password'), step('Połączenie', 'wifi'), step('Lista zdjęć', 'list')] }] },
          { id: 'canon', name: 'Canon', about: 'Jeszcze nieobsługiwany', ready: false, consent: '', ways: [] }];
      }
      case 'camera_connect': if (!['fujifilm bluetooth', 'nikon home', 'nikon direct'].includes(args.route.make + ' ' + args.route.way)) throw 'Ten aparat nie jest jeszcze obsługiwany'; if (K.phase !== 'off') throw 'Połączenie z aparatem już trwa'; K.phase = 'search'; K.error = null; return;
      case 'camera_choose': if (args.which == null) { K.phase = 'search'; return; } K.name = K.cams[args.which]; K.phase = K.phase === 'network' ? 'password' : 'bluetooth'; return;
      case 'camera_forget': K.saved = false; return;
      case 'camera_answer': K.phase = K.phase === 'pair' ? 'join' : 'wifi'; return;
      case 'camera_leave': K.phase = 'off'; if (K.queue?.run === 'going') K.queue.run = 'halted'; return;
      case 'camera_halt': K.queue.run = 'halted'; return;
      case 'camera_resume': K.queue.run = 'going'; K.queue.error = null; if (K.phase === 'off') K.phase = 'search'; return;
      case 'camera_fetch': {
        const o = args.order, by = h => card.find(p => p.handle === h);
        if (o.target == null && o.items.some(i => i.session == null) && !o.name) throw 'Podaj nazwę folderu.';
        if (o.name) { fill(o.place + '\\' + o.name, 0, '2026-12-24', 12, 0, 0); rev++; }
        const task = raw => i => ({ name: by(i.handle).name.replace('JPG', raw ? 'RAF' : 'JPG'), photo: i.handle, raw, state: 'wait' });
        K.queue = { serial: (K.queue?.serial ?? 0) + 1, run: 'going', failed: [], error: null, tasks: [...o.items.filter(i => i.jpg).map(task(false)), ...o.items.filter(i => i.raw).map(task(true))] };
        K.trip = o.items[0].session != null ? { name: 'Urodziny Zosi', root: sessions[1].root } : o.target != null ? { name: 'cel', root: sessions.find(s => s.id === o.target).root } : { name: o.name, root: o.place + '\\' + o.name };
        return;
      }
      // telefon: okno pyta o stan, a test udaje, że telefon coś przysłał
      case 'phone': { const t = PH.trip; return JSON.parse(JSON.stringify({ on: PH.on, qr: PH.on && PH.at ? PH.qr : null, at: PH.on ? PH.at : null, code: PH.code, net: 'Dom', ready: !!PH.to, trip: t && { ...t, root: t.root, tape: t.tape ?? [] } })); }
      case 'phone_open': if (K.phase !== 'off') throw 'Najpierw rozłącz aparat'; if (PH.trip?.over) PH.trip = null; PH.on = true; return;
      case 'phone_aim': PH.to = null; if (args.name === 'Portrety') throw 'Taki folder już tu jest.'; if (args.target == null && !args.name) throw 'Podaj nazwę folderu.'; PH.to = args; return;
      case 'phone_code': PH.code = '4817'; return;
      case 'phone_end': PH.on = false; PH.code = null; if (PH.trip) { PH.trip.over = true; PH.trip.phones.forEach(p => { p[3] = false; }); if (!PH.trip.got) PH.trip = null; } return;
      case 'open': { open = sessions.findIndex(s => s.root === args.path); const list = shots.filter(x => x[2] === open).slice(0, 12).map((x, id) => ({ id, name: x[1], camera: 'X-S20', time: x[3], copies: [], jpg: rel(x[0] - 1), raw: null })); window.list = list; return { root: args.path, shots: list, turn: ++turn, errors: [], marks: {}, legacy: [], gone: [], cover: ((i) => i < 0 ? null : i)(list.findIndex(x => shots.filter(y => y[2] === open)[x.id][0] === sessions[open].chosen)) }; }
      case 'snapshot': return { turn, info: window.list.map(() => ({ sharp: 70, expo: 80, total: 72, noise: 1, clarity: 80, width: 6000, height: 4000, blown: 0, crushed: 0 })), failed: {}, series: window.list.map(x => [x.id]) };
      case 'charts': return { hist: [], map: [], cols: 0 };
      case 'fullscreen': return args.on;
      // kolaż: odbitki i kartka to proste obrazki w tych samych proporcjach co z programu
      case 'collage_sheet': {
        const x = shots[args.id - 1], q = args.print, r = q.ratio ?? x[4], f = q.frame, m = !f ? 0 : { print: .015 + .085 * f.width, deckle: .035 + .075 * f.width, instant: .035 + .05 * f.width }[f.kind], low = f?.kind === 'instant' ? m * 3.6 : m, s = Math.min(r, 1), W = r + 2 * m * s, H = 1 + (m + low) * s;
        const k = args.long / Math.max(W, H), c = document.createElement('canvas'), g = c.getContext('2d'); c.width = Math.round(W * k); c.height = Math.round(H * k);
        g.fillStyle = '#f8f6f1'; g.fillRect(0, 0, c.width, c.height);
        const hue = args.id * 47 % 360, a = g.createLinearGradient(0, 0, 0, c.height); a.addColorStop(0, `hsl(${hue} 34% 66%)`); a.addColorStop(1, `hsl(${(hue + 40) % 360} 30% 26%)`); g.fillStyle = a; g.fillRect(m * s * k, m * s * k, r * k, k);
        return new Response(await new Promise(r => c.toBlob(r))).arrayBuffer();
      }
      case 'collage_ground': {
        const c = document.createElement('canvas'), g = c.getContext('2d'), r = args.collage.ratio; c.width = Math.round(args.side * Math.min(1, r)); c.height = Math.round(c.width / r);
        g.fillStyle = { white: '#f4f3f0', cream: '#efe4cc', notebook: '#e9edf5', cardboard: '#b08a5b', album: '#232326', own: '#7b8f7a' }[args.collage.ground.card]; g.fillRect(0, 0, c.width, c.height);
        return new Response(await new Promise(r => c.toBlob(r, 'image/jpeg'))).arrayBuffer();
      }
      case 'collage_save': {
        const o = args.order, a = o.aim, s = a.to === 'session' ? sessions.findIndex(s => s.id === a.id) : a.to === 'replace' ? shots[a.id - 1][2] : -1;
        window.made = o;
        if (s >= 0) { shots.push([shots.length + 1, o.name, s, shots.findLast(x => x?.[2] === s)[3] + 60, o.collage.ratio, 2, 2, null, false, null, 5e6, 1, 0, 0, true]); rev++; }
        return { name: o.name + '.' + o.kind, folder: s >= 0 ? sessions[s].root.split('\\').pop() : a.to === 'folder' ? a.path.split('\\').pop() : 'Desktop', bytes: 5e6, size: [6000, 4500], listed: s >= 0 };
      }
      case 'collage_clip': return 2e6;
      case 'collage_open': if (window.broken) throw window.broken; return { collage: { ...window.made.collage, prints: window.made.collage.prints.map((p, i) => ({ ...p, name: shots[window.made.ids[i] - 1][1] + '.JPG', from: '1-1' })) }, ids: window.made.ids.map((id, i) => window.missing === i ? null : id), lost: window.missing == null ? [] : [shots[window.made.ids[window.missing] - 1][1] + '.JPG'] };
      case 'collage_show': case 'collage_close': return;
      // praca z Claude Code: odpowiedzi zapisuje test, a nie AI
      case 'ai_state': if (window.aiBroken) throw window.aiBroken; return { ...AIF.state, jobs: AIF.jobs.map(({ ids, ...j }) => ({ ...j, ready: j.kind === 'wybor' && AIF.rows[j.id] ? j.total : AIF.rows[j.id]?.length ?? 0 })), notes: AIF.notes.length };
      case 'ai_setup': Object.assign(AIF.state.setup, args); return;
      case 'ai_folder': if (args.log) AIF.state.log = 'D:\\Dzienniki'; else { AIF.state.dir = 'D:\\Wymiana\\PhotoSelector AI'; AIF.jobs = []; } return true;
      case 'ai_rules': return '# Ocena zdjęć\n\n## Jak oceniać\n\n1. Czy najważniejsze miejsce jest ostre?\n2. Oczy otwarte, mina naturalna.\n\n## Odpowiedź\n\nOcena 0–100 i jedno zdanie, dlaczego.';
      case 'ai_open': case 'ai_mark': case 'ai_note': return;
      case 'ai_prepare': { const o = args.order, s = sessions[shots[o.ids[0] - 1][2]], id = o.kind + '-20261227-10150' + AIF.jobs.length; AIF.jobs.unshift({ id, kind: o.kind, session: s.root.split('\\').pop(), sid: s.id, time: '2026-12-27 10:15:00', total: o.ids.length, eye: o.eye, words: o.words, saved: null, ids: o.ids }); return id; }
      case 'ai_lesson': return AIF.lesson[args.id] ?? null;
      case 'ai_scores': case 'ai_picks': case 'ai_plans': return JSON.parse(JSON.stringify(AIF.rows[args.id] ?? []));
      case 'ai_view': { const c = document.createElement('canvas'), g = c.getContext('2d'); c.width = 600; c.height = 400; const hue = args.nr * 67 % 360, a = g.createLinearGradient(0, 0, 0, 400); a.addColorStop(0, `hsl(${hue} ${args.after ? 14 : 44}% 66%)`); a.addColorStop(1, `hsl(${args.after ? 40 : hue + 40} 30% 26%)`); g.fillStyle = a; g.fillRect(0, 0, 600, 400); return new Response(await new Promise(r => c.toBlob(r))).arrayBuffer(); }
      case 'ai_save': { const j = AIF.jobs.find(x => x.id === args.id); j.saved = j.session + ' AI'; fill(ROOT + '\\' + j.saved, 0, '2026-07-18', args.nrs.length, 0, 0); rev++; return { folder: j.saved, done: args.nrs.length, failed: 0, error: null }; }
      case 'ai_forget': AIF.jobs = AIF.jobs.filter(x => x.id !== args.id); return;
      case 'ai_notes': return JSON.parse(JSON.stringify(AIF.notes));
      case 'ai_export': return 'C:\\Pulpit\\photoselector-poprawki.json';
      case 'card_list': return window.own ?? [];
      case 'card_add': window.own = [{ id: 7, name: args.name }]; return 7;
    }
  } } };
}
async function start(browser, kind, size = { width: 1440, height: 900 }) {
  const page = await browser.newPage({ viewport: size }), errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(WAIT);
  // przy tysiącach zdjęć prawdziwe JPG, jak w programie: SVG przeglądarka rysuje w głównym wątku i strona staje
  const jpgs = kind !== 'many' ? null : (await page.evaluate(() => Array.from({ length: 12 }, (_, i) => {
    const c = document.createElement('canvas'), g = c.getContext('2d'); [c.width, c.height] = i % 4 === 2 ? [600, 900] : [900, 600];
    for (let n = 0; n < 400; n++) { g.fillStyle = `hsl(${i * 30 + n % 40} 35% ${20 + n * 7 % 60}%)`; g.fillRect(n * 97 % c.width, n * 61 % c.height, 160, 120); }
    return c.toDataURL('image/jpeg', .85).split(',')[1];
  }))).map(x => Buffer.from(x, 'base64'));
  await page.route('http://photo.localhost/**', route => {
    const id = +route.request().url().match(/(\d+)(\?\d+)?$/)[1], tall = (id - 1) % 4 === 2 && kind !== 'offline', [w, h] = tall ? [600, 900] : [900, 600], hue = id * 47 % 360;
    if (jpgs) return route.fulfill({ contentType: 'image/jpeg', body: jpgs[(id - 1) % 12] });
    route.fulfill({ contentType: 'image/svg+xml', body: `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><defs><linearGradient id="a" x2="0" y2="1"><stop stop-color="hsl(${hue} 34% 66%)"/><stop offset="1" stop-color="hsl(${(hue + 40) % 360} 30% 26%)"/></linearGradient></defs><rect width="100%" height="100%" fill="url(#a)"/><circle cx="${w * .62}" cy="${h * .4}" r="${h * .16}" fill="hsl(${hue} 50% 80%)"/></svg>` });
  });
  await page.addInitScript(fake, { kind });
  await page.goto(pathToFileURL(path.resolve(__dirname, '../ui/index.html')).href);
  return { page, errors, key: k => page.keyboard.press(k), text: s => page.locator(s).textContent(),
    calls: m => page.evaluate(m => window.calls.filter(c => c.method === m).map(c => c.args), m), at: (f, a) => page.evaluate(f, a),
    shot: async name => { if (process.env.PHOTOSELECTOR_SCREENSHOTS) { await page.waitForTimeout(450); await page.screenshot({ path: 'target/lib-' + name + '.png' }); } },
    end: async () => { assert.deepEqual(errors, []); await page.close(); } };
}
const go = name => `#library [data-a="${name}"]`;
/** Napisy w otwartym menu nie są ucięte, a samo menu mieści się w oknie. */
async function menuFits(page, name) {
  const bad = await page.locator('#library .pop').evaluate(e => {
    const r = e.getBoundingClientRect(), cut = [...e.querySelectorAll('.opt')].filter(b => b.scrollWidth > b.clientWidth + 1).map(b => b.textContent);
    return [...cut, ...e.scrollWidth > e.clientWidth + 1 ? ['przewija się w bok'] : [], ...r.left < 0 || r.right > innerWidth || r.top < 0 || r.bottom > innerHeight ? [`poza oknem: ${[r.left, r.top, r.right, r.bottom].map(Math.round)}`] : []];
  });
  assert.deepEqual(bad, [], `menu ${name} przy ${JSON.stringify(page.viewportSize())}`);
}

/** Sesje, wejście do selekcji i powrót, filtry, kolejność, układy i ulubione. */
async function browse(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  assert.equal(await page.locator('#library .head2 .ver').textContent(), '0.3.0');
  assert.equal(await text('#library .stage h1'), 'Ania i Marek');
  assert.ok((await text('#library .stage')).includes('Ostatnia selekcja') && (await text('#library .stage')).includes('Zostało 204'));
  assert.ok(await page.locator('header').isHidden() && await page.locator('#work').isHidden());
  await shot('scena');
  // taśma i strzałki zmieniają scenę, Enter otwiera
  assert.deepEqual(await page.locator('#library .t b').first().textContent(), 'Ania i Marek');
  await key('ArrowRight');
  assert.equal(await text('#library .stage h1'), 'Urodziny Zosi');
  await key('ArrowLeft');
  await page.click('#library .stage .main');
  await page.waitForSelector('#strip,#stage .photo');
  assert.deepEqual((await calls('open')).at(-1), { path: ROOT + '\\Wesele\\Ania i Marek', session: true });
  assert.ok(await page.locator('#library').isHidden() && await page.locator('header').isVisible());
  assert.equal(await text('#folder'), 'Ania i Marek');
  const before = (await calls('library_star')).length;
  await key('h');
  assert.equal((await calls('library_star')).length, before);
  await key('k');
  await key('Escape');
  await page.waitForSelector('#library .stage h1');
  assert.equal((await calls('mark')).length, 1);
  // skróty selekcji nie działają w bibliotece
  await key('k'); await key('Delete');
  assert.equal((await calls('mark')).length, 1);

  // serduszko na sesji i kolejność
  await page.click('#library .stage .heart');
  assert.deepEqual((await calls('library_star')).at(-1), { id: 100000, on: true });
  await page.click(go('menu:sort'));
  await shot('kolejnosc'); await menuFits(page, 'kolejności');
  await page.click(go('sort:name'));
  assert.deepEqual((await page.locator('#library .t b').allTextContents()).slice(0, 3), ['Ania i Marek', 'Bieszczady', 'Gdańsk nocą']);
  await page.click(go('menu:sort')); await page.click(go('way:1'));
  assert.ok((await page.locator('#library .t b').first().textContent()).startsWith('Zima'));
  await page.click(go('menu:sort')); await page.click(go('sort:date'));
  // filtry: włączony widać i da się wyłączyć jednym kliknięciem
  await page.click(go('menu:cam')); await menuFits(page, 'aparatów'); await page.click(go('filter:cam:NIKON Z5_2'));
  assert.equal(await page.locator('#library .t').count(), 3);
  await page.click(go('filter:open:1'));
  assert.equal(await page.locator('#library .t').count(), 2);
  await shot('filtry');
  await page.click(go('wipe'));
  assert.equal(await page.locator('#library .t').count(), 8);
  await page.click(go('menu:more')); await shot('wiecej');
  // długie nazwy obiektywów nie wchodzą na sąsiednią kolumnę
  await at(() => { window.lenses = B.lenses; B.lenses = ['NIKKOR Z 24-120mm f/4 S', 'XF100-400mmF4.5-5.6 R LM OIS WR']; renderLib(); });
  for (const width of [1440, 1000]) { await page.setViewportSize({ width, height: 900 }); await menuFits(page, 'filtrów'); }
  await page.setViewportSize({ width: 1440, height: 900 }); await at(() => { B.lenses = window.lenses; renderLib(); });
  await page.click(go('filter:date:2025-'));
  assert.equal(await page.locator('#library .t').count(), 2);
  await page.click(go('filter:open:1')); await page.click(go('menu:mark')); await page.click(go('filter:mark:edit')); await page.click(go('menu:cam')); await page.click(go('filter:cam:X-S20'));
  assert.ok((await text('#library .lempty')).includes('Nic nie pasuje'));
  await shot('brak');
  await page.click('#library .lempty .main');

  // domyślnie bez RAW-ów, które nie mają JPG; oznaczone do edycji i foldery z samymi RAW-ami widać zawsze
  await at(async () => { const own = T.shots.filter(x => x[2] === 2); own[0][11] = own[1][11] = 2; own[1][7] = 'edit'; own[2][11] = 1; T.shots.filter(x => x[2] === 7).forEach(x => x[11] = 2); T.bump(); await again(); });
  const size = () => at(() => [2, 7].map(i => B.sessions.find(s => s.id === 100000 + i)?.photos.length));
  const show = async v => { await page.click(go('menu:more')); await page.click(go('show:' + v)); await page.waitForFunction(() => !pulling); };
  assert.deepEqual(await size(), [409, 40]);
  await show('all');
  assert.deepEqual(await size(), [410, 40]);
  await show('raw');
  assert.deepEqual(await size(), [409, 40]);
  await shot('tylko-raw');
  await page.click('#library .filters .chip.on .x');
  await page.waitForFunction(() => !pulling);
  assert.equal(await at(() => S.show), 'jpg');
  await page.click(go('tools')); await shot('ustawienia-pokazuj'); await key('Escape');

  // oś czasu: miesiące, nazwy, foldery
  await page.click(go('layout:wall'));
  assert.equal(await page.locator('#library .k').count(), 8);
  await shot('os');
  // usuwanie sesji wprost z karty: przyciski widać po najechaniu, a przed zmianą jest pytanie
  const bins = '#library .k[data-id="100001"] .wipe';
  await page.locator('#library .k[data-id="100001"]').scrollIntoViewIfNeeded();
  await page.hover('#library .k[data-id="100001"]');
  assert.equal(await page.locator(bins).evaluate(e => getComputedStyle(e).opacity), '1');
  await shot('os-usuwanie');
  await page.click(bins + ' [data-a="whole:100001"]');
  await page.waitForSelector('#ask[open]');
  assert.ok((await text('#askTitle')).startsWith('Usunąć') && await page.locator('#askYes').getAttribute('class') === 'warn');
  await page.click('#askNo');
  assert.equal(await page.locator('#library .k').count(), 8);
  assert.equal(await page.locator('#library .rail [data-m]').count(), 6);
  await page.click(go('month:2025-12'));
  assert.ok(await page.locator('#library .k[data-id="100006"]').isVisible());
  await page.click(go('rail:names')); await shot('nazwy');
  assert.equal(await page.locator('#library .n').count(), 8);
  await page.click(go('rail:dirs')); await shot('foldery');
  await page.click(go(`filter:dir:${ROOT}\\\\Wyjazdy`.replace(ROOT, 'C:\\\\Zdjęcia')));
  assert.equal(await page.locator('#library .k').count(), 2);
  await page.click(go('wipe'));
  await at(() => { document.activeElement.blur(); document.querySelector('#library .scroll').scrollTop = 0; });
  await key('ArrowDown'); await key('ArrowRight');
  assert.ok(await at(() => document.activeElement.matches('.k>.hit')));

  // ulubione: zdjęcia i sesje; odznaczone zostaje na miejscu do wyjścia z widoku
  await key('3');
  await shot('ulubione');
  assert.equal(await page.locator('#library .duo .k').count(), 4);
  const favs = await at(() => B.shown.length);
  await page.locator('#library .ph .fv').first().click();
  assert.equal(await at(() => B.shown.length), favs);
  assert.equal((await calls('library_heart')).at(-1).on, false);
  await key('1'); await key('3');
  assert.equal(await at(() => B.shown.length), favs - 1);
  // nieudany zapis cofa serduszko i widać dlaczego
  await at(() => { window.failNext = 'library_heart'; });
  await page.locator('#library .ph .fv').first().click();
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('test błędu library_heart'));
  assert.ok(await page.locator('#library .ph .fv').first().evaluate(e => e.classList.contains('on')));
  await page.click('#dismiss');
  // wybrany układ zostaje po ponownym uruchomieniu
  await page.reload();
  await page.waitForSelector('#library .k');
  assert.deepEqual(await at(() => [B.layout, B.rail, B.view]), ['wall', 'dirs', 'sessions']);
  // ustawienia: foldery biblioteki
  await page.click(go('tools'));
  await shot('ustawienia');
  await at(() => { window.picked = 'D:\\Karta'; });
  await page.click(go('add'));
  await page.waitForFunction(() => B.sessions.length === 9);
  // drugi raz ten sam folder, potem leżący w innym, a na końcu bez zdjęć, które program czyta
  const add = async set => { await at(x => { Object.assign(window, { strange: null, inside: null, picked: 'D:\\Karta' }, x); return addPlace(); }, set); return [await text('#message'), await page.locator('#noteAct').isVisible()]; };
  await key('Escape');
  assert.deepEqual(await add({}), ['„Karta” jest już w bibliotece.', true]);
  await page.click('#noteAct'); assert.deepEqual(await at(() => [B.view, B.sessions.find(s => s.id === B.at).root, $('notice').hidden]), ['photos', 'D:\\Karta\\Nowa', true]);
  await at(() => { B.view = 'sessions'; renderLib(); });
  assert.deepEqual(await add({ picked: 'D:\\Karta\\Stara', inside: { within: 'D:\\Karta' } }), ['„Stara” jest już w bibliotece, bo leży w „Karta”.', true]);
  await page.click('#noteAct'); assert.ok((await text('#message')).includes('jeszcze wczytuje'));
  assert.deepEqual(await add({ picked: 'D:\\Karta\\Wycieczka', inside: { within: 'D:\\Karta' }, strange: { PNG: 31, HEIC: 2 } }), ['W „Wycieczka” nie ma zdjęć, które program czyta. Czyta JPG, RAF, NEF i ARW, a tu są: PNG (31), HEIC (2).', false]); await shot('zle-pliki');
  assert.deepEqual(await add({ picked: 'D:\\Karta\\Pusty', inside: { within: 'D:\\Karta' }, strange: {} }), ['W „Pusty” nie ma zdjęć.', false]);
  await at(() => { S.note = ''; note(); });
  await page.click(go('tools'));
  await page.click('[data-place="D:\\\\Karta"]');
  await page.waitForFunction(() => B.places.length === 1);
  // błąd otwierania sesji zostawia bibliotekę na ekranie
  await key('Escape');
  await at(() => { window.failNext = 'open'; });
  await page.locator('#library .hero .main').click();
  await page.waitForFunction(() => document.querySelector('#message').textContent.includes('test błędu open'));
  assert.ok(await page.locator('#library').isVisible());
  await t.end();
}

/** Zdjęcia: wirtualna lista, podgląd, zaznaczanie i dodawanie do folderu. */
async function photos(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  await key('2');
  await page.waitForSelector('#library .ph');
  assert.ok(await page.locator('#library .ph').count() < 120);
  await shot('zdjecia');
  // rzędy mają pełną szerokość i nic nie nachodzi
  assert.ok(await at(() => F.items.every(i => i.rows.slice(0, -1).every(r => Math.abs(r.photos.reduce((w, p) => w + p.ratio * r.h, i.gap * (r.photos.length - 1)) - flowBox.clientWidth) < 1))));
  // skok do miesiąca, podgląd, strzałki, powrót w to samo miejsce
  await page.click(go('month:2026-05'));
  const top = await at(() => scroller.scrollTop);
  assert.ok(top > 1000);
  const first = await at(() => [...document.querySelectorAll('#library .ph')].find(c => c.getBoundingClientRect().top > 200).dataset.p);
  await page.click(`#library .ph[data-p="${first}"] .hit`);
  assert.ok(await page.locator('#look').isVisible());
  await page.waitForFunction(() => document.querySelector('#look .who').textContent.includes('f/1,4'));
  await shot('podglad');
  await key('ArrowRight');
  assert.equal(await at(() => B.look.id), +first + 1);
  await key('h');
  assert.equal((await calls('library_heart')).at(-1).id, +first + 1);
  // okładka: wybór, zapis po odświeżeniu listy i powrót do dobieranej automatycznie
  const auto = await at(() => B.byId.get(B.look.id).s.cover.id), front = () => at(() => { const s = B.byId.get(B.look.id).s; return [s.cover.id, document.querySelector('#look .cv').textContent]; });
  await page.click('#look [data-l=cover]');
  assert.deepEqual([(await calls('library_cover')).at(-1), await front()], [{ id: +first + 1, on: true }, [+first + 1, 'Okładka sesji']]);
  await shot('okladka');
  await at(() => again()); assert.equal((await front())[0], +first + 1);
  await key('o'); assert.deepEqual([(await calls('library_cover')).at(-1).on, (await front())[1]], [false, 'Ustaw jako okładkę']);
  assert.ok(Number.isInteger(auto));
  await key(' ');
  // małe zdjęcie rośnie od razu, z Ctrl jeszcze bardziej, a zwykły klik wraca do całości
  const big = () => page.waitForFunction(() => { const i = document.querySelector('#look .exact'), z = B.look.zoom; return z?.k && i.naturalWidth && i.style.width === i.naturalWidth * z.k + 'px' && i.naturalWidth * z.k > z.seen; });
  await big(); const first1 = await at(() => B.look.zoom.k);
  const cursor = () => page.evaluate(() => getComputedStyle(document.querySelector('#look .view')).cursor);
  assert.equal(await cursor(), 'zoom-out'); await page.keyboard.down('Control'); assert.equal(await cursor(), first1 === 4 ? 'default' : 'zoom-in'); await page.mouse.click(700, 450); await page.keyboard.up('Control'); await big();
  assert.equal(await at(() => B.look.zoom.k), Math.min(4, first1 * 2));
  await page.mouse.click(700, 450); assert.equal(await at(() => B.look.zoom), null);
  // szybkie zamknięcie i otwarcie nie może zostawić pustego podglądu
  await at(() => { const id = B.look.id; look.close(); openLook(id); });
  await page.waitForTimeout(100);
  assert.equal(await page.locator('#look .fine').count(), 1);
  await key('ArrowLeft'); await key('Escape');
  assert.ok(await page.locator('#look').isHidden());
  assert.equal(await at(() => scroller.scrollTop), top);
  assert.equal(await at(() => document.activeElement.closest('.ph')?.dataset.p), first);
  // to samo z zaznaczenia, ale tylko przy jednym zdjęciu
  await at(id => { pick2(id); renderLib(); }, +first);
  await page.waitForSelector(go('cover')); await shot('okladka-zaznaczenie');
  await at(id => { pick2(id + 1); renderLib(); }, +first); assert.equal(await page.locator(go('cover')).count(), 0);
  await at(id => { pick2(id + 1); renderLib(); }, +first); await page.click(go('cover'));
  assert.deepEqual([(await calls('library_cover')).at(-1), await at(() => B.picked.size), await at(id => B.byId.get(id).s.cover.id, +first)], [{ id: +first, on: true }, 0, +first]);
  await at(() => { S.note = ''; note(); }); await page.locator(`#library .ph[data-p="${first}"] .hit`).focus();
  // z podglądu do selekcji tego zdjęcia i z powrotem w to samo miejsce
  await key('Enter');
  await key('Enter');
  await page.waitForSelector('#stage .photo');
  const name = await at(id => B.byId.get(+id).name, first);
  assert.ok((await text('#stage .cap')).includes(name));
  await page.click('#pick');
  await page.waitForSelector('#library .ph');
  assert.equal(await at(() => scroller.scrollTop), top);

  // zaznaczanie: spacja, Shift i kliknięcie zakresu, cała sesja
  await at(id => focusPhoto(+id), first);
  await key(' ');
  assert.equal(await at(() => B.picked.size), 1);
  await page.locator(`#library .ph[data-p="${+first + 3}"] .hit`).click({ modifiers: ['Shift'] });
  assert.equal(await at(() => B.picked.size), 4);
  await shot('zaznaczone');
  await key('Control+a');
  assert.equal(await at(() => B.picked.size), 1348);
  await key('Escape');
  assert.equal(await at(() => B.picked.size), 0);
  await page.locator('#library .many').first().click();
  const n = await at(() => B.picked.size);
  assert.ok(n > 50);
  // okno: domyślnie nowy folder i przenoszenie
  await page.click(go('into'));
  assert.ok(await page.locator('#intoGo').isDisabled());
  await page.fill('#intoName', 'Portrety');
  await page.waitForFunction(() => document.querySelector('#intoSaid').textContent.includes('już tu jest'));
  assert.ok(await page.locator('#intoGo').isDisabled());
  await page.fill('#intoName', 'Najlepsze');
  await page.waitForSelector('#intoGo:enabled');
  await shot('okno');
  assert.ok((await text('#intoGo')).startsWith('Przenieś ' + n));
  await page.click('#intoCopy');
  await page.waitForFunction(() => document.querySelector('#intoSaid').textContent.includes('Zajmą'));
  await page.click('#intoOld');
  assert.ok(await page.locator('#intoGo').isDisabled());
  await shot('okno2');
  await page.click('#intoNew'); await page.click('#intoMove');
  await page.click('#intoPlaces button >> nth=1');
  await page.waitForSelector('#intoGo:enabled');
  await key('2'); // skróty biblioteki nie działają pod oknem
  await page.click('#intoGo');
  const sent = (await calls('transfer')).at(-1).order;
  assert.deepEqual([sent.move, sent.name, sent.place, sent.ids.length, sent.target], [true, 'Najlepsze', ROOT + '\\Rodzina', n, null]);
  await page.waitForFunction(() => document.querySelector('#library .slot')?.textContent.includes('Przenoszenie'));
  await at(() => T.job({ ...B.job, done: 40 }));
  await shot('trwa');
  // w trakcie można dalej pracować
  await key('1'); await key('2');
  await at(() => window.finish());
  await page.waitForFunction(() => document.querySelector('#library .slot')?.textContent.includes('Przeniesiono'));
  await shot('gotowe');
  await page.click(go('undojob'));
  await page.waitForFunction(() => document.querySelector('#library .slot')?.textContent.includes('Cofnięto'));
  await page.click(go('closejob'));
  assert.equal(await page.locator('#library .slot').count(), 0);
  await covers(page, { at, calls, key, shot });
  await take(page, { at, calls, key, shot });
  await t.end();
}

/** Odrzucone ze wszystkich sesji: lista, cofnięcie, Kosz i przywracanie. */
async function drops(browser) {
  let t = await start(browser, 'offline'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  const real = await at(() => T.shots.filter(x => x[7] === 'drop' && x[2] < 8).length), away = await at(() => T.shots.filter(x => x[7] === 'drop' && x[2] === 8).length);
  assert.ok(real > 100 && away > 0);
  assert.equal(await text('#library .bin b'), String(real + away));
  await page.click(go('drops'));
  await page.waitForSelector('#library.drops .ph');
  await shot('odrzucone');
  assert.ok(await at(() => B.shown.every(p => p.mark === 'drop')) && (await text('#library .title2')).includes(`Na odłączonym dysku: ${away}`));
  assert.ok((await text(go('bin'))).includes(`Przenieś ${real} uj`));
  assert.equal(await page.locator('#library .ph.out').count(), 0);
  assert.equal(await page.locator(go('menu:mark')).count(), 0);
  // zaznaczone: cofnięcie odrzucenia albo Kosz tylko dla nich
  await page.locator('#library .ph .ck').nth(0).click(); await page.locator('#library .ph .ck').nth(1).click();
  assert.ok((await text(go('bin'))).includes('Przenieś 2 ujęcia'));
  assert.equal(await page.locator(go('into')).count(), 0);
  await shot('odrzucone-zaznaczone');
  await page.click(go('undrop'));
  await page.waitForFunction(n => B.drops.length === n, real + away - 2);
  assert.equal((await calls('library_undrop')).at(-1).ids.length, 2);
  assert.equal(await at(() => B.picked.size), 0);
  // z dużego podglądu
  await page.locator('#library .ph .hit').first().click();
  await page.click('#look [data-l=undrop]');
  await page.waitForFunction(n => B.drops.length === n && $('look').open, real + away - 3);
  await key('Escape');
  await page.waitForFunction(() => !B.look);
  // filtr zawęża listę i to, co trafi do Kosza
  await page.click(go('menu:cam')); await page.click(go('filter:cam:NIKON Z5_2'));
  const some = await at(() => B.shown.length);
  assert.ok(some > 0 && some < real - 3 && (await text(go('bin'))).includes(`Przenieś ${some} uj`));
  await page.click(go('bin'));
  await shot('odrzucone-pytanie');
  assert.ok(await page.locator('#confirm').isVisible() && !(await calls('library_purge')).length);
  await key('Escape');
  assert.ok(await page.locator('#confirm').isHidden() && !(await calls('library_purge')).length);
  await page.click(go('wipe'));
  // RAW zostaje, gdy tak wybrano: mniejszy rozmiar i uwaga
  await at(() => { S.pairs = false; renderLib(); });
  assert.ok((await text('#library .title2')).includes('RAW zostaną na dysku'));
  assert.equal(await at(() => binSize(B.shown.slice(0, 1))), 1e7);
  await at(() => { S.pairs = true; renderLib(); });
  const want = await at(() => B.shown.filter(p => !p.s.offline).map(p => p.id));
  await page.click(go('bin')); await page.click('#confirmPurge');
  await page.waitForFunction(n => B.drops.length === n, away);
  assert.deepEqual((await calls('library_purge')).at(-1), { ids: want, raw: true });
  assert.ok((await text('#message')).includes(`Przeniesiono do Kosza: ${want.length * 2} plik`));
  assert.equal(await page.locator(go('bin')).count(), 0);
  await shot('odrzucone-po');
  await page.click(go('unbin'));
  await page.waitForFunction(n => B.drops.length === n, want.length + away);
  assert.equal(await page.locator(go('unbin')).count(), 0);
  // odrzucony RAW bez JPG widać tutaj, choć na zwykłej liście go nie ma
  assert.ok(await at(async () => { const x = T.shots.find(x => x?.[7] === 'drop'); x[11] = 2; x[12] = 0; T.bump(); await again(); return B.shown.some(p => p.id === x[0]) && !B.photos.some(p => p.id === x[0]); }));
  // błąd zostawia listę bez zmian, a w trakcie przenoszenia Kosz jest niedostępny
  await at(() => { window.failNext = 'library_purge'; });
  const n = await at(() => B.drops.length);
  await page.click(go('bin')); await page.click('#confirmPurge');
  await page.waitForFunction(() => $('message').textContent.includes('test błędu'));
  assert.equal(await at(() => B.drops.length), n);
  await at(() => { B.job = { ended: false, done: 0, total: 1 }; renderLib(); });
  assert.ok(await page.locator(go('bin')).isDisabled());
  await at(() => { B.job = null; renderLib(); });
  await key('1');
  assert.ok(await page.locator('#library .stage h1').isVisible());
  await t.end();

  // nic nie odrzucono
  t = await start(browser, 'normal');
  await t.page.waitForSelector('#library .stage h1');
  await t.at(async () => { T.shots.forEach(x => { if (x[7] === 'drop') x[7] = null; }); T.bump(); await again(); });
  assert.equal(await t.page.locator('#library .bin b').count(), 0);
  await t.key('4');
  assert.ok((await t.text('#library .lempty')).includes('Nic nie jest odrzucone'));
  await t.shot('odrzucone-brak');
  await t.end();
}

/** Trudne stany i małe okno. */
/** „Kopiuj zdjęcia…” z menu sesji: wybór, rozmiar, zdjęcia z ramką, schowek i folder. */
async function take(page, { at, calls, key, shot }) {
  const text = s => page.locator(s).textContent(), last = async m => (await calls(m)).at(-1);
  await at(() => { B.view = 'sessions'; B.layout = 'scene'; renderLib(); });
  for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h });
    await page.click(go('menu:stage')); await page.click('#library [data-a^="take:"]');
    assert.ok(await page.locator('#takeClip').isDisabled() && await page.locator('#takeHoles').isHidden());
    const p = page.locator('#takeList button'); await p.nth(1).click(); await p.nth(0).click();
    await page.waitForSelector('#takeHoles:not([hidden])'); await shot('kopiuj-' + w);
    assert.ok(await page.locator('#take').evaluate(e => { const r = e.getBoundingClientRect(), b = $('takeClip').getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && b.bottom <= r.bottom && b.right <= r.right && $('takeList').clientHeight > 100 && e.scrollWidth <= e.clientWidth; }), 'okno kopiowania ' + w);
    if (w === 900) await key('Escape');
  }
  const ids = await at(() => TAKE.list.slice(0, 2).map(p => p.id));
  assert.equal(await text('#takeClip'), 'Kopiuj 2 zdjęcia do schowka');
  await page.click('[data-share="0"]'); await page.click('[data-holes=webp]'); await page.click('#takeClip');
  await page.waitForFunction(() => !$('take').open);
  assert.deepEqual(await last('clip_copy'), { ids, side: 0, format: 'webp', name: null });
  assert.ok((await at(() => S.note)).startsWith('W schowku: 2 zdjęcia, 3,0 MB. Wklej klawiszami Ctrl+V'));
  assert.deepEqual(await at(() => { const s = JSON.parse(localStorage.getItem('settings')); return [s.share, s.holes]; }), [0, 'webp']);
  // numerowane nazwy: zera z przodu, własne miejsce na numer i zapis gotowych zdjęć w folderze
  assert.deepEqual(await at(() => [['ppt44', 7, 9], ['ppt44', 7, 20], ['ppt44_', 7, 120], ['ppt_$N', 3, 10], ['$n - Babia Góra', 1, 5], [' ', 2, 10]].map(x => copyName(...x))), ['ppt44_7', 'ppt44_07', 'ppt44_007', 'ppt_03', '1 - Babia Góra', '02']);
  const names = () => page.locator('#takeSaid').textContent(), own = async () => { await page.click(go('menu:stage')); await page.click('#library [data-a^="take:"]'); };
  await own(); assert.ok(await page.isHidden('#takeName') && await page.isHidden('#takeSaid') && await page.isDisabled('#takeSave'));
  await page.click('[data-names=count]'); assert.equal(await page.inputValue('#takeName'), await at(() => TAKE.of)); assert.equal(await names(), 'Tu zobaczysz nazwy.');
  await page.keyboard.type('ppt44'); await page.click('#takeAll'); const many = await at(() => TAKE.list.length);
  assert.equal(await names(), await at(() => { const n = TAKE.list.length; return `Od ${copyName('ppt44', 1, n)}.jpg do ${copyName('ppt44', n, n)}.jpg`; }));
  await page.locator('#takeList button').nth(0).click(); assert.deepEqual(await page.locator('#takeList button').evaluateAll(a => a.slice(0, 3).map(b => b.dataset.nr ?? '')), ['', '1', '2']);
  await page.fill('#takeName', 'a/b'); assert.ok((await names()).startsWith('Nazwa nie może mieć') && await page.isDisabled('#takeSave') && await page.isDisabled('#takeClip') && await page.isEnabled('#takeInto'));
  await page.fill('#takeName', 'ppt44');
  for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h }); await shot('kopiuj-numery-' + w);
    assert.ok(await page.locator('#take').evaluate(e => { const r = e.getBoundingClientRect(); return r.right <= innerWidth && r.bottom <= innerHeight && $('takeList').clientHeight > 100 && e.scrollWidth <= e.clientWidth && [...e.querySelectorAll('.how button, .how input')].every(b => { const q = b.getBoundingClientRect(); return !q.width || q.right <= r.right && q.bottom <= r.bottom && b.scrollWidth <= b.clientWidth + 1; }); }), 'numery ' + w);
  }
  // zamknięte okno Windows nic nie zapisuje, a zajęta nazwa zostawia wybór na miejscu
  await page.click('#takeSave'); assert.equal((await calls('clip_save')).length, 0);
  await at(() => { window.chosen = 'C:\\Users\\ktos\\Desktop\\Wpis'; window.nameTaken = true; }); await page.click('#takeSave');
  await page.waitForSelector('#takeSaid.bad'); assert.ok((await names()).includes('ppt44_1.jpg') && await page.isVisible('#take'));
  await at(() => { window.nameTaken = false; }); await page.click('#takeSave'); await page.waitForFunction(() => !$('take').open);
  const kept = await last('clip_save'); assert.deepEqual([kept.name, kept.to, kept.side, kept.format, kept.ids.length], ['ppt44', 'C:\\Users\\ktos\\Desktop\\Wpis', 0, 'webp', many - 1]);
  assert.ok((await at(() => S.note)).includes('Folder: Pulpit › Wpis.'));
  // nazwa wpisana dla tej sesji wraca, a zwykłe kopiowanie zostaje bez numerów
  await own(); assert.deepEqual(await at(() => [TAKE.count, TAKE.name]), [false, 'ppt44']); await key('Escape');
  await at(() => { window.chosen = null; localStorage.removeItem('copyNames'); });
  // do folderu: to samo okno co zwykle, ale od razu z kopiowaniem
  await page.click(go('menu:stage')); await page.click('#library [data-a^="take:"]'); await page.click('#takeAll'); assert.equal(await text('#takeAll'), 'Odznacz wszystkie');
  await page.click('#takeInto'); assert.ok(await page.locator('#into').isVisible() && await page.locator('#take').isHidden());
  assert.deepEqual([await page.locator('#intoCopy').getAttribute('aria-pressed'), await at(() => B.into.chosen.length > 2)], ['true', true]);
  // dowolne miejsce na komputerze: okno Windows, ostatnio używane i samo kopiowanie
  assert.equal(await text('#intoTitle'), 'Kopiuj do folderu');
  await at(() => { window.spots = ['C:\\Users\\ktos\\Documents\\Do druku', 'E:\\']; });
  await page.click('#intoAway'); await page.waitForSelector('#intoLast [data-spot2]');
  assert.deepEqual([await page.isDisabled('#intoGo'), await page.isHidden('#intoWay'), await page.locator('#intoLast [data-spot2]').allTextContents()], [true, true, ['Do drukuDokumenty › Do druku', 'Dysk E:Teraz niedostępny']]);
  assert.ok(await page.locator('#intoLast [data-spot2]').nth(1).isDisabled());
  // okno Windows zamknięte bez wyboru niczego nie zmienia
  await page.click('#intoPick'); assert.ok(await page.isDisabled('#intoGo'));
  await at(() => { window.chosen = 'C:\\Users\\ktos\\Desktop\\Dla rodziny'; }); await page.click('#intoPick'); await page.waitForSelector('#intoGo:enabled');
  assert.match(await text('#intoSaid'), /Zdjęcia zostaną też w bibliotece\. Zajmą/); assert.equal(await text('#intoSpot small'), 'Pulpit › Dla rodziny');
  for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h }); await shot('inne-miejsce-' + w);
    assert.ok(await page.locator('#into').evaluate(e => { const r = e.getBoundingClientRect(), b = $('intoGo').getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight && b.bottom <= r.bottom && e.scrollWidth <= e.clientWidth; }), 'inne miejsce ' + w);
  }
  await page.click('#intoGo'); await page.waitForFunction(() => document.querySelector('#library .slot')?.textContent.includes('Skopiowano'));
  const sent = (await last('transfer')).order; assert.deepEqual([sent.outside, sent.move, sent.place, sent.target], [true, false, 'C:\\Users\\ktos\\Desktop\\Dla rodziny', null]);
  await page.click(go('showjob')); assert.equal((await calls('transfer_show')).length, 1); await page.click(go('closejob'));
  await at(() => { S.share = 2048; S.holes = 'jpg'; remember(); });
}
/** „Usuń oryginały”: trzy grupy, zaznaczanie i to, co po nich zostanie. */
async function spare(page, { at, calls, shot, pickMore }) {
  const text = s => page.locator(s).first().textContent(), last = async () => (await calls('library_purge_originals')).at(-1), before = await at(() => [innerWidth, innerHeight]);
  await at(() => {
    const row = (id, name, x) => ({ id, name, files: 1, size: 12e6, hidden: false, raw: false, mark: null, versions: [], waiting: [], shown: null, ...x }), color = { ...DULL, style: 'retro' }, sign = { name: 'Logo', x: 1, y: 1, size: .2, power: 1 };
    window.originals = [row(9001, 'DSCF1', { raw: true, versions: [{ id: 3, edit: { effects: { seed: 1, paper: {}, frame: {} }, sign }, signed: true }] }), row(9002, 'DSCF2', { files: 2, size: 30e6, hidden: true, versions: [{ id: 4, edit: { color }, signed: false }] }),
      row(9003, 'DSCF3', { waiting: [{ color, crop: { angle: 0, x: 0, y: 0, w: .5, h: 1 } }], shown: 5 }), ...Array.from({ length: 23 }, (_, i) => row(9010 + i, 'X' + i, {}))];
  });
  await at(() => { window.binFull = true; }); await pickMore('spare:100000'); await page.waitForSelector('#spare[open]');
  await page.click('#spareAll'); assert.match(await text('#spareHot'), /^W Koszu może zabraknąć miejsca/);
  await page.click('#spareNo'); await at(() => { window.binFull = false; });
  await pickMore('spare:100000'); await page.waitForSelector('#spare[open]');
  assert.deepEqual([await page.locator('#spare .gh h3').allTextContents(), await text('#spare summary b')], [['Mają gotową wersję (2)', 'Mają tylko zapisane ustawienia (1)'], 'Bez innej wersji (23)']);
  assert.ok(await page.isDisabled('#spareYes') && await page.isDisabled('#spareNone'));
  await page.click('#spareAll');
  assert.deepEqual([await text('#spareOf'), await text('#spareYes'), await page.isHidden('#spareHot'), await page.isDisabled('#spareAll')], ['Zaznaczone: 3 z 26, zwolnisz 54,0 MB', 'Przenieś 3 oryginały do Kosza', true, true]);
  assert.match(await text('[data-spare="9001"]'), /RAW zostaje.*1 gotowa wersja.*znak wodny/); assert.match(await text('[data-spare="9002"]'), /Nadpisane zdjęcie.*Oryginał jest dziś ukryty/); assert.match(await text('[data-spare="9003"]'), /Kadr, styl „Retro”.*program go zapisze/);
  for (const [w, h] of [[900, 600], [1440, 900]]) {
    await page.setViewportSize({ width: w, height: h }); await shot('oryginaly-' + w);
    assert.ok(await page.locator('#spare').evaluate(e => { const r = e.getBoundingClientRect(), b = $('spareYes').getBoundingClientRect(); return r.top >= 0 && r.right <= innerWidth && b.bottom <= r.bottom && b.right <= r.right && $('spareList').clientHeight > 90 && e.scrollWidth <= e.clientWidth; }), 'okno oryginałów ' + w);
  }
  await page.click('[data-spare="9002"]'); await page.click('#spare summary'); await page.click('[data-spare="9010"]'); assert.match(await text('#spareHot'), /Bez innej wersji: 1/);
  await page.click('[data-spare="9010"]'); await at(() => { window.unready = true; }); await page.click('#spareYes'); await page.waitForSelector('#library .slot');
  assert.deepEqual(await last(), { id: 100000, picks: [{ id: 9001, files: 1, size: 12e6 }, { id: 9003, files: 1, size: 12e6 }] });
  assert.match(await at(() => S.note), /Pominięto: 1\. c: gotowy plik/); assert.match(await text('#library .slot'), /W Koszu Windows: 2 pliki/);
  await at(() => { window.unready = false; window.originals = []; S.note = ''; B.sent = null; note(); renderLib(); }); await page.setViewportSize({ width: before[0], height: before[1] });
}
/** Okładka z kafelka sesji i z selekcji. */
async function covers(page, { at, calls, key, shot }) {
  const cur = id => at(id => { const s = session(id); return [s.chosen, s.cover.id]; }, id);
  for (const layout of ['wall', 'scene']) for (const [w, h] of [[1440, 900], [900, 600]]) {
    await page.setViewportSize({ width: w, height: h });
    await at(l => { B.view = 'sessions'; B.layout = l; renderLib(); }, layout);
    if (layout === 'scene') {
      await page.click(go('menu:stage')); await shot('wiecej-' + w);
      assert.ok(await page.locator('#library .stage .pop').evaluate(e => { const r = e.getBoundingClientRect(); return r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && document.elementFromPoint(r.left + 40, r.bottom - 30).closest('.bad')?.textContent === 'Usuń sesję'; }), 'menu sesji ' + w);
    }
    const b = page.locator(`#library [data-a^="title:"]`).first(), id = +(await b.getAttribute('data-a')).slice(6);
    await b.hover(); await shot(`okladka-${layout}-${w}`);
    if (layout === 'scene') await key('Escape');
    if (layout === 'scene') assert.ok(await page.locator('#library .acts').evaluate(e => e.scrollWidth <= e.clientWidth && e.getBoundingClientRect().right <= innerWidth), 'przyciski sesji ' + w);
    if (layout === 'scene') await page.click(go('menu:stage'));
    await b.click();
    assert.ok(await page.locator('#covers').isVisible());
    assert.equal(await page.locator('#coversAuto').isVisible(), false);
    const pick = await page.locator('#coversAll button[aria-pressed=false]').nth(2).getAttribute('data-p');
    await shot(`okladki-${layout}-${w}`);
    assert.ok(await page.locator('#covers').evaluate(e => { const r = e.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight; }));
    await page.click(`#coversAll [data-p="${pick}"]`);
    assert.equal(await page.locator('#covers').isVisible(), false);
    assert.deepEqual([(await calls('library_cover')).at(-1), await cur(id)], [{ id: +pick, on: true }, [+pick, +pick]]);
    if (layout === 'scene') await page.click(go('menu:stage'));
    await b.click(); await page.click('#coversAuto');
    assert.deepEqual([(await calls('library_cover')).at(-1), (await cur(id))[0]], [{ id: +pick, on: false }, null]);
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  // w selekcji: klawisz O bez dodatkowej ikony na zdjęciu, a po powrocie kafelek pokazuje wybrane
  const id = await at(() => B.list[0].id);
  await at(id => enter(session(id)), id);
  await page.waitForSelector('#stage .tools');
  await page.waitForTimeout(200);
  assert.deepEqual(await at(() => [...document.querySelectorAll('#stage .tools .h')].map(b => b.offsetWidth)), Array(10).fill(44));
  await key('o');
  assert.equal((await calls('session_cover')).at(-1).on, true);
  assert.match(await page.textContent('#message'), /okładką tej sesji/);
  await shot('okladka-selekcja');
  await at(() => openLibrary()); assert.notEqual((await cur(id))[0], null);
  await at(id => enter(session(id)), id);
  await page.waitForSelector('#stage .tools');
  const front = await at(() => S.front); assert.ok(front != null);
  await at(i => { S.cur = i; render(); }, front);
  // pasek narzędzi mieści się na zdjęciu poziomym i pionowym także w najmniejszym oknie
  await page.setViewportSize({ width: 900, height: 600 });
  const kinds = new Set();
  for (let i = 0; i < 2; i++) {
    await at(i => { if (i === 1) [S.info[i].width, S.info[i].height] = [4000, 6000]; S.cur = i; render(); }, i); await page.waitForTimeout(80);
    const [tall, ok] = await at(() => { const t = document.querySelector('#stage .tools').getBoundingClientRect(), p = document.querySelector('#stage .photo').getBoundingClientRect(); return [aspect(S.cur) < 1, t.left >= p.left + 13 && t.right <= p.right && [...document.querySelectorAll('#stage .tools .h')].every(b => b.offsetWidth >= 20)]; });
    if (!kinds.has(tall)) await shot('okladka-pasek-' + (tall ? 'pion' : 'poziom'));
    kinds.add(tall); assert.ok(ok, 'pasek narzędzi, zdjęcie ' + i);
  }
  assert.equal(kinds.size, 2);
  await page.setViewportSize({ width: 1440, height: 900 });
  await at(i => { S.cur = i; render(); }, front);
  await key('o'); assert.deepEqual([(await calls('session_cover')).at(-1).on, await at(() => S.front)], [false, null]);
  await at(() => openLibrary()); assert.equal((await cur(id))[0], null);
}
async function states(browser) {
  let t = await start(browser, 'empty');
  await t.page.waitForSelector('#library .lempty h2');
  assert.ok((await t.text('#library .lempty')).includes('Dodaj folder ze zdjęciami'));
  await t.shot('pusta');
  await t.at(() => { window.picked = 'D:\\Zdjęcia'; });
  await t.page.click('#library .lempty .main');
  await t.page.waitForSelector('#library .stage h1');
  await t.end();
  t = await start(browser, 'loading');
  await t.page.waitForFunction(() => document.querySelector('#library .lempty')?.textContent.includes('340 z 1200'));
  await t.shot('wczytywanie');
  await t.at(() => T.scan(null));
  await t.page.waitForFunction(() => document.querySelector('#library .lempty')?.textContent.includes('Nie ma tu zdjęć'));
  await t.end();
  t = await start(browser, 'offline');
  await t.page.waitForSelector('#library .stage h1');
  await t.page.locator('#library .t', { hasText: 'Stare lata' }).click();
  assert.ok(await t.page.locator('#library .stage .main').isDisabled());
  await t.key('Enter');
  assert.equal((await t.calls('open')).length, 0);
  assert.ok((await t.text('#library .stage .main')).includes('Dysk odłączony'));
  await t.shot('odlaczony');
  // dysk jest, ale folderu na nim nie ma
  await t.at(async () => { T.places[1].gone = true; T.bump(); await again(); });
  assert.ok((await t.text('#library .stage .main')).includes('Brak folderu') && await t.page.locator('#library .stage .main').isDisabled());
  assert.ok(!(await t.text('#library')).includes('Dysk odłączony'));
  await t.shot('brak');
  await t.end();
}
/** Zdjęcia przeniesione w Eksploratorze: ostrzeżenie, lista i zgoda. */
async function moved(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  assert.ok(await page.locator('#moved').isHidden());
  const tell = async (shots, places = []) => { await at(a => T.moved({ shots: a.shots, rows: [['C:\\Zdjęcia\\Las', 'C:\\Zdjęcia\\Wyjazdy\\Las 2026', a.shots - 2], ['C:\\Zdjęcia\\Koncert w parku', 'C:\\Zdjęcia\\Koncerty\\W parku', 2]], unclear: 3, places: a.places }), { shots, places }); await page.click(go('tools')); await page.click('#libRefresh'); await page.waitForSelector('#moved:visible'); await key('Escape'); };
  await tell(14);
  assert.ok((await text('#movedText')).includes('14') && (await text('#movedText')).includes('Pliki zostaną tam, gdzie są'));
  await shot('przeniesione');
  await page.click('#movedShow');
  assert.ok((await text('#movesList')).includes('Zdjęcia › Wyjazdy › Las 2026') && (await text('#movesMore')).includes('3'));
  await shot('przeniesione2');
  await key('2'); // skróty biblioteki nie działają pod oknem
  await key('Escape');
  assert.ok(await page.locator('#moves').isHidden() && await at(() => B.view) === 'sessions');
  // „Nie teraz” chowa tylko to samo pytanie, a bez zgody nic się nie dzieje
  await page.click('#movedLater');
  assert.ok(await page.locator('#moved').isHidden());
  assert.deepEqual([await calls('library_adopt'), await calls('library_forget')], [[], []]);
  await tell(20, ['D:\\Stare']);
  await at(() => { window.failNext = 'library_adopt'; });
  await page.click('#movedYes');
  await page.waitForFunction(() => $('message').textContent.includes('test błędu library_adopt'));
  assert.ok(await page.locator('#moved').isVisible());
  await page.click('#movedShow');
  assert.ok((await text('#movesMore')).includes('D:\\Stare'));
  await page.click('#movesYes');
  await page.waitForFunction(() => $('message').textContent.includes('Zaktualizowano'));
  assert.ok(await page.locator('#moved').isHidden() && await page.locator('#moves').isHidden());
  await tell(5);
  await page.click('#movedShow'); await page.click('#movesForget');
  await page.waitForSelector('#moved', { state: 'hidden' });
  assert.equal((await calls('library_forget')).length, 1);
  await page.setViewportSize({ width: 900, height: 600 });
  await tell(15); await shot('male-przeniesione');
  const apart = () => at(() => document.querySelector('#library .stage h1').getBoundingClientRect().top >= document.querySelector('#library nav.bar').getBoundingClientRect().bottom);
  assert.ok(await apart());
  await page.click('#dismiss'); await shot('male-przeniesione2'); assert.ok(await apart());
  assert.ok(await at(() => document.body.scrollWidth <= 900 && $('moved').getBoundingClientRect().bottom <= document.querySelector('#library').getBoundingClientRect().top + 1));
  await t.end();
}
async function small(browser) {
  const t = await start(browser, 'normal', { width: 900, height: 600 }), { page, key, at, shot } = t;
  await page.waitForSelector('#library .stage h1');
  const fits = async what => {
    const out = await at(() => [...document.querySelectorAll('#library button,#into[open] button,#into[open] input,#look[open] button')].filter(b => b.offsetParent && !b.closest('.tape,.scroll,.years,.scale,.pickl') && getComputedStyle(b).visibility !== 'hidden').map(b => [b.getBoundingClientRect(), b.textContent || b.title]).filter(([r]) => r.left < -1 || r.top < -1 || r.right > innerWidth + 1 || r.bottom > innerHeight + 1).map(x => x[1]));
    assert.deepEqual(out, [], what);
    // paski nie mogą zachodzić na siebie
    const hit = await at(() => { const b = [...document.querySelectorAll('#library .bar,#library .stage h1,#library .stage .main')].filter(x => x.offsetParent && !x.closest('.scroll')), out = []; b.forEach((x, i) => b.slice(i + 1).forEach(y => { const p = x.getBoundingClientRect(), q = y.getBoundingClientRect(); if (!x.contains(y) && !y.contains(x) && Math.min(p.right, q.right) - Math.max(p.left, q.left) > 2 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 2) out.push(x.textContent.slice(0, 30) + ' / ' + y.textContent.slice(0, 30)); })); return out; });
    assert.deepEqual(hit, [], what);
  };
  for (const layout of ['scene', 'wall']) {
    await page.click(go('layout:' + layout));
    for (const [k, name] of [['1', 'sesje'], ['2', 'zdjecia'], ['3', 'ulubione'], ['4', 'odrzucone']]) {
      if (layout === 'wall' && k === '3') continue;
      await key(k); await shot(`male-${layout}-${name}`); await fits(layout + ' ' + name);
      if (k === '3') await key('1');
    }
    await key('1');
  }
  await key('2'); await key('Control+a'); await shot('male-zaznaczone'); await fits('zaznaczone');
  await page.click(go('into')); await page.fill('#intoName', 'Nowy'); await shot('male-okno'); await fits('okno');
  await key('Escape'); await key('Escape');
  await page.locator('#library .ph .hit').first().click(); await shot('male-podglad'); await fits('podgląd');
  await t.end();
}
/** Import z aparatu: łączenie, wybór, kolejka, przerwanie, dokończenie i „Brakuje RAW”. */
async function camera(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t, c = name => `#camera [data-cam="${name}"]`, tick = () => page.waitForTimeout(330);
  const phase = (p, more = {}) => at(([p, more]) => Object.assign(K, { phase: p }, more), [p, more]).then(tick);
  await page.waitForSelector('#library .stage h1');
  await page.evaluate(() => document.fonts.ready);
  await shot('aparat-przycisk');
  await page.click(go('camera'));
  await page.waitForSelector(c('connect'));
  assert.ok(await page.locator('#library').isHidden());
  assert.match(await page.inputValue('#camName'), /^\d{4}-\d\d-\d\d$/);
  // marki podaje program: obsługiwana jest wybrana, a następna tylko widoczna
  await page.waitForSelector(c('make:canon'));
  assert.deepEqual(await page.locator('#camera .mk').evaluateAll(l => l.map(b => [b.getAttribute('aria-pressed'), b.disabled])), [['true', false], ['false', false], ['false', true]]);
  assert.equal(await page.locator('#camera .wayrow').count(), 0);
  assert.equal(await text('#camera h1'), 'Wybierz aparat');
  await shot('aparat-1');
  // nazwa, której nie da się użyć, jest wyjaśniona od razu
  await page.fill('#camName', 'Portrety');
  await page.waitForFunction(() => $('camSaid').classList.contains('bad'));
  await page.fill('#camName', 'Wigilia 2026');
  await page.waitForFunction(() => $('camSaid').textContent.endsWith('Wigilia 2026'));
  await page.click(c('connect')); await tick();
  assert.equal(await text('#camera .eye'), 'Szukam aparatu');
  await phase('choose', { cams: ['X-S20', 'X-T5'] });
  await page.click(c('choose:0'));
  await phase('consent');
  assert.ok((await text('#camera .lead')).includes('MENU/OK') && (await text('#camera h1')) === 'X-S20');
  assert.equal(await page.locator('#camera .steps .ok').count(), 2);
  await shot('aparat-2');
  await phase('off', { error: 'Aparat czeka na zgodę. Naciśnij na nim MENU/OK i spróbuj jeszcze raz.' });
  assert.equal(await text('#camera .eye'), 'Nie połączono');
  await page.click(c('connect'));
  await phase('on', { link: 1, seen: 50, gone: [['dscf8000', Date.parse('2026-12-23T12:00:00Z') / 1000]] });
  await page.click(c('pick'));
  // lista dochodzi w trakcie, a „wszystkie” obejmuje też to, co dopiero przyjdzie
  await page.click(c('flip'));
  assert.ok(await page.locator(c('fetch')).isDisabled());
  await at(() => { K.seen = 216; }); await tick();
  assert.deepEqual(await at(() => [IM.shown.length, IM.chosen.length]), [119, 119]);
  assert.ok((await text('#camera [data-c=see]')).includes('Nowe119') && (await text('#camera [data-c=see]')).includes('Wszystkie216'));
  await page.click(c('flip'));
  assert.equal(await at(() => IM.chosen.length), 0);
  assert.ok(await page.locator('#camera .ph').count() < 80 && await page.locator('#camera .ph img[src]').count() > 10);
  // zakres z Shift, format dla całej kolejki, strzałki
  const h = await at(() => IM.shown.slice(0, 12).map(p => p.handle));
  await page.click(c('toggle:' + h[0])); await page.click(c('toggle:' + h[9]), { modifiers: ['Shift'] });
  assert.equal(await at(() => IM.chosen.length), 10);
  assert.equal(await text(c('fetch')), 'Pobierz 10 plików');
  await page.click(c('fmt:both'));
  assert.ok(/Pobierz 1\d plików/.test(await text(c('fetch'))));
  await page.locator(c('toggle:' + h[0])).focus(); await key('ArrowRight'); await key(' ');
  assert.equal(await at(() => IM.chosen.length), 9);
  await key('Control+a');
  assert.equal(await at(() => IM.chosen.length), 119);
  await tick(); await shot('aparat-3');
  await page.click('#camera .to'); await shot('aparat-4');
  await page.click('#camOld');
  await page.waitForSelector('#camTargets [aria-pressed=true]');
  await page.click('#camNew');
  await key('Escape');
  assert.ok(await page.locator('#camTo').isHidden() && await page.locator('#camera .cgrid').isVisible());
  // posiadane zdjęcia mają podpis, a do tej samej sesji nie idą drugi raz
  await page.click(c('see:all')); await at(() => { camGrid.scrollTop = 1e6; }); await tick();
  assert.ok((await page.locator('#camera .tag:visible').allTextContents()).includes('Masz JPG i RAW'));
  await shot('aparat-5');
  await at(() => { IM.fresh = false; IM.target = 100001; IM.sets.list = new Set(IM.photos.filter(p => p.have).map(p => p.handle)); camRender(); });
  assert.equal(await text(c('fetch')), 'Nic do pobrania');
  await at(() => { IM.fresh = true; camRender(); });
  await page.click(c('see:new')); await at(() => { IM.shown.forEach(p => picks().add(p.handle)); camRender(); });
  await page.click(c('fetch'));
  await page.waitForSelector('#camera.load .rw').catch(async () => { throw new Error(JSON.stringify(await at(() => [IM.screen, IM.wrong, IM.sending, S.note, K.queue?.run, IM.queue?.run, calls.slice(-6).map(c => c.method), calls.filter(c => c.method === 'report').map(c => c.args.text)]))); });
  const sent = (await calls('camera_fetch')).at(-1).order;
  assert.deepEqual([sent.items.length, sent.target, sent.place, sent.name, sent.items.every(i => i.jpg && i.session === null)], [119, null, ROOT + '\\Wesele', 'Wigilia 2026', true]);
  assert.ok(sent.need > 119 * 1e7);
  assert.ok(await page.locator(c('cull')).isDisabled());
  const done = n => at(n => K.queue.tasks.slice(0, n).forEach(t => { t.state = 'done'; }), n).then(tick);
  await done(40); await shot('aparat-6');
  assert.ok((await text('#camera .rows')).includes('40 z 119') && /zostało około \d+ min/.test(await text('#camera .lead')));
  // przycisk nie jest podmieniany przy każdym odświeżeniu postępu
  await at(() => { window.kept = document.querySelector('#camera [data-cam=halt]'); });
  await done(41);
  assert.ok(await at(() => window.kept.isConnected));
  // pobieranie trwa, gdy użytkownik wraca do biblioteki
  await page.click(c('back'));
  assert.equal(await text('#library [data-cam-badge]'), `41 z ${await at(() => K.queue.tasks.length)}`);
  await shot('aparat-biblioteka');
  await page.click(go('camera'));
  await page.click(c('halt')); await tick();
  assert.equal(await text('#camera .eye'), 'Przerwano');
  assert.ok(await page.locator('#camera .acts .main').textContent() === 'Dokończ pobieranie' && await page.locator(c('cull')).count() === 0);
  await page.click(c('resume')); await tick();
  await done(119);
  await page.click(c('cull'));
  await page.waitForSelector('#strip,#stage .photo');
  assert.deepEqual((await calls('open')).at(-1), { path: ROOT + '\\Wesele\\Wigilia 2026', session: true });
  assert.ok(await page.locator('#camera').isHidden() && await page.locator('#library').isHidden());
  // koniec pobierania w trakcie selekcji: komunikat i dołączone RAW-y
  const opened = (await calls('open')).length;
  await at(() => { K.queue.tasks.forEach(t => { t.state = 'done'; }); K.queue.run = 'done'; K.phase = 'off'; });
  await page.waitForFunction(n => window.calls.filter(c => c.method === 'open').length > n, opened);
  await page.waitForFunction(() => $('message').textContent.startsWith('Pobrano z aparatu'));

  // „Brakuje RAW”: każdy RAW wraca do sesji swojego JPG, a odrzucone pomijamy
  await key('Escape');
  await page.waitForSelector('#library .stage h1');
  await at(() => { T.shots.filter(x => x[2] === 1).forEach(x => { x[11] = 1; x[12] = 0; }); T.bump(); });
  await page.click(go('camera'));
  await page.click(c('connect')); await phase('on', { link: 2, seen: 216 });
  await page.click(c('pick')); await page.click(c('see:raw')); await tick(); await shot('aparat-7');
  const kept = await at(() => T.shots.filter(x => x[2] === 1 && x[7] !== 'drop' && K.card.find(p => p.name === x[1] + '.JPG').raw).length);
  assert.deepEqual([await at(() => IM.chosen.length), await text(c('fetch'))], [kept, `Pobierz ${kept} ${await at(n => filesWord(n).split(' ')[1], kept)}`]);
  await page.click(c('fetch')); await page.waitForSelector('#camera.load .rw');
  const raws = (await calls('camera_fetch')).at(-1).order;
  assert.ok(raws.items.every(i => i.raw && !i.jpg && i.session === 100001));
  // zerwane połączenie: powód i dokończenie, które samo łączy się od nowa
  await at(() => { K.queue.tasks[0].state = 'done'; K.queue.run = 'halted'; K.phase = 'off'; K.error = 'Utracono połączenie z aparatem: aparat przestał odpowiadać'; }); await tick();
  assert.ok((await text('#camera .lead')).startsWith('Utracono połączenie'));
  await shot('aparat-8');
  await page.click(c('resume')); await tick();
  assert.equal(await text('#camera .eye'), 'Łączenie z aparatem');
  await at(() => { K.phase = 'on'; K.queue.tasks.forEach(t => { t.state = 'done'; }); K.queue.tasks[3].state = 'failed'; K.queue.failed = ['DSCF1003.RAF: Na karcie nie ma już pliku DSCF1003.RAF.']; K.queue.run = 'done'; K.phase = 'off'; }); await tick();
  assert.ok((await text('#camera .lead')).includes('Nie udało się: 1. DSCF1003'));
  await shot('aparat-9');
  await key('Escape');
  assert.ok(await page.locator('#library').isVisible());
  // najmniejsze okno
  await page.setViewportSize({ width: 900, height: 600 });
  const fits = async what => { await page.waitForTimeout(120); assert.deepEqual(await at(() => [...document.querySelectorAll('#camera :is(button,h1,h2,input,p),#library .head2 button')].filter(e => e.checkVisibility() && !e.closest('.pickl,.cgrid,.ctape,.shade')).filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.left < -1 || r.right > innerWidth + 1 || r.top < -1 || r.bottom > innerHeight + 1); }).map(e => e.dataset.cam ?? e.dataset.a ?? e.tagName + e.textContent)), [], what); };
  await fits('biblioteka'); await shot('aparat-male-0');
  await page.click(go('camera'));
  await fits('połączenie'); await shot('aparat-male-1');
  await page.click(c('connect')); await phase('on', { link: 3 }); await page.click(c('pick')); await page.click(c('see:new')); await tick(); await page.locator('#camera .hit').first().click();
  await fits('wybór'); await shot('aparat-male-2');
  await page.click('#camera .to'); await fits('dokąd'); await shot('aparat-male-3'); await page.keyboard.press('Escape');
  await page.click(c('fetch')); await page.waitForSelector('#camera.load .rw'); await fits('pobieranie'); await shot('aparat-male-4');
  await t.end();
}
/** Nikon: dwie drogi, wybór sieci z listy, hasło, parowanie i RAW znaleziony później. */
async function nikon(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t, c = name => `#camera [data-cam="${name}"]`, tick = () => page.waitForTimeout(330);
  const phase = (p, more = {}) => at(([p, more]) => Object.assign(K, { phase: p }, more), [p, more]).then(tick);
  const route = async () => (await calls('camera_connect')).at(-1).route;
  await page.waitForSelector('#library .stage h1');
  await page.evaluate(() => document.fonts.ready);
  await page.click(go('camera'));
  await page.click(c('make:nikon'));
  // domowa sieć jest pierwsza, a nazwy trzeba tu podać samemu
  assert.deepEqual(await page.locator('#camera .wayrow button').evaluateAll(l => l.map(b => [b.textContent, b.getAttribute('aria-pressed')])), [['Domowa sieć', 'true'], ['Wi-Fi aparatu', 'false']]);
  assert.ok((await text('#camera .lead')).includes('Połącz z komputerem') && await text(c('connect')) === 'Znajdź aparat');
  assert.equal(await page.inputValue('#camPre'), 'DSC');
  await page.fill('#camPre', 'nik'); await shot('nikon-1');
  await page.press('#camPre', 'Enter'); await tick();
  assert.deepEqual(await route(), { make: 'nikon', way: 'home', prefix: 'NIK' });
  assert.equal(await text('#camera .eye'), 'Szukam aparatu');
  await phase('pair', { name: 'Nikon, adres 192.168.0.12', code: '1652' });
  assert.ok(await text('#camera h1') === '1652' && (await text('#camera .lead')).includes('ten sam kod') && await page.locator('#camera .steps .now').textContent() === '2Połączenie');
  await shot('nikon-2');
  await page.click(c('same')); await tick(); assert.equal((await calls('camera_answer')).length, 1); assert.equal(await text('#camera .eye'), 'Łączę się z aparatem');
  await phase('off', { error: 'Nie widać aparatu w tej sieci.' });

  // Wi-Fi aparatu: lista sieci, za krótkie hasło, potem dobre
  await page.click(c('way:direct')); assert.ok((await text('#camera .lead')).includes('Połącz z urz. intelig.') && await page.locator('#camPre').count() === 0);
  await page.click(c('connect')); await tick(); assert.equal(await text('#camera .eye'), 'Szukam sieci');
  await phase('network', { cams: ['Z5_2_7001234', 'Dom', 'Sąsiad <b>', ...Array.from({ length: 9 }, (_, i) => 'Sieć ' + i)] });
  assert.ok(await page.locator('#camera .nets button').count() === 12 && await page.locator('#camera .nets b').count() === 0);
  await shot('nikon-3');
  await page.click(c('nets')); await tick(); assert.equal((await calls('camera_choose')).at(-1).which, null);
  await phase('network'); await page.click(c('choose:0')); await tick();
  assert.ok(await at(() => document.activeElement.id === 'camPass'));
  await page.keyboard.type('krotk'); await key('Enter'); await tick();
  assert.ok((await text('#camera .lead')).includes('co najmniej 8') && (await calls('camera_answer')).length === 1);
  await page.keyboard.type('ie12'); await shot('nikon-4');
  // odświeżanie stanu nie kasuje tego, co ktoś właśnie wpisuje
  await tick(); assert.equal(await page.inputValue('#camPass'), 'krotkie12');
  await key('Enter'); await tick();
  assert.equal((await calls('camera_answer')).at(-1).text, 'krotkie12');
  assert.equal(await page.locator('#camPass').count(), 0);
  assert.ok(await at(() => !JSON.stringify(localStorage).includes('krotkie12')));

  // RAW z drugiej karty dochodzi do zdjęcia, które już jest na liście, a kolejność ustala czas
  await at(() => {
    const p = (handle, name, taken, raw = null) => ({ handle, name, taken, raw });
    K.card.splice(0, K.card.length, p(1, 'ZET_0001.JPG', '20261230T100000'), p(2, 'ZET_0002.JPG', '20261230T120000'), p(1, 'ZET_0001.JPG', '20261230T100000', 9));
  });
  await phase('on', { link: 1, seen: 2, name: 'Nikon Z5II' });
  await page.click(c('pick')); await at(() => { K.seen = 3; }); await tick();
  assert.deepEqual(await at(() => [IM.photos.length, IM.shown.map(p => p.handle), IM.by.get(1).raw, IM.known]), [2, [2, 1], 9, 3]);
  // aparat podał nazwy, więc program zna już ich początek
  assert.equal(await at(() => localStorage.getItem('importPrefix')), 'ZET');
  await page.click(c('flip')); await page.click(c('fmt:raw')); await page.click(c('fetch')); await page.waitForSelector('#camera.load .rw');
  assert.deepEqual((await calls('camera_fetch')).at(-1).order.items.map(i => [i.handle, i.raw]), [[1, true]]);

  // dokańczanie po zerwaniu może znów zapytać o hasło, a potem wraca do pobierania
  await at(() => { K.queue.run = 'halted'; K.phase = 'off'; K.error = 'Utracono połączenie'; }); await tick();
  await page.click(c('resume')); await phase('password');
  assert.ok(await page.locator('#camPass').isVisible() && await page.locator('#camera.connect').count() === 1);
  await phase('wifi'); assert.equal(await page.locator('#camera.load').count(), 1);

  // zapamiętane hasło można usunąć
  await at(() => { K.queue = null; K.error = null; K.saved = true; }); await phase('off');
  await page.setViewportSize({ width: 900, height: 600 });
  const fits = async what => { await page.waitForTimeout(120); assert.deepEqual(await at(() => { const top = document.querySelector('#camera .chead').getBoundingClientRect().bottom; return [...document.querySelectorAll('#camera .cstage :is(button,h1,p,input,.lseg)')].filter(e => e.checkVisibility() && !e.closest('.nets')).filter(e => { const r = e.getBoundingClientRect(); return r.left < 0 || r.right > innerWidth || r.top < top - 24 || r.bottom > innerHeight; }).map(e => e.dataset.cam ?? e.tagName + e.textContent); }), [], what); };
  // bez marki, której i tak nie ma jeszcze w programie
  await at(() => { IM.makes.pop(); IM.screen = 'connect'; camRender(); });
  await fits('Wi-Fi aparatu'); await shot('nikon-male-1');
  await page.click(c('forget')); await tick();
  assert.ok((await calls('camera_forget')).length === 1 && await page.locator(c('forget')).count() === 0);
  await page.click(c('way:home')); await fits('domowa sieć'); await shot('nikon-male-2');
  await page.click(c('connect')); await phase('network'); await fits('sieci'); await shot('nikon-male-3');
  await phase('password', { name: 'Z5_2_7001234' }); await fits('hasło'); await shot('nikon-male-4');
  await t.end();
}
/** Zdjęcia z telefonu: kod, wybór sesji, odbieranie z dwóch telefonów i selekcja w trakcie. */
async function phone(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t, c = name => `#camera [data-cam="${name}"]`, tick = async () => { await page.waitForTimeout(150); await at(() => telAsk().then(camRender)); };
  await page.waitForSelector('#library .stage h1');
  await page.evaluate(() => document.fonts.ready);
  await page.click(go('camera')); await page.click(c('from:tel'));
  await page.waitForSelector('#camera .qr svg');
  assert.deepEqual([await text('#camera h1'), await at(() => cam.className), await page.locator('#camTo').isVisible()], ['Zeskanuj kod telefonem', 'connect tel', true]);
  assert.ok((await text('#camera .how')).includes('Komputer jest w sieci „Dom”.'));
  // telefon widzi dokładnie to, co jest wybrane obok
  await page.fill('#camName', 'Wigilia 2026'); await tick();
  assert.deepEqual((await calls('phone_aim')).at(-1), { target: null, place: ROOT + '\\Wesele', name: 'Wigilia 2026' });
  await shot('telefon-1');
  await page.click('#camOld'); await tick();
  assert.ok((await calls('phone_aim')).at(-1).target >= 100000);
  await page.click('#camNew');
  await page.click(c('typed')); await tick();
  assert.ok((await text('#camera .addr')).includes('192.168.1.20:8642, a potem kod 4817'));
  await shot('telefon-2');
  await at(() => { PH.code = null; }); await tick();
  assert.equal(await text(c('typed')), 'Pokaż nowy kod');
  // komputer stracił sieć
  await at(() => { PH.at = null; }); await tick();
  assert.ok(await text('#camera h1') === 'Połącz komputer z siecią' && await page.locator('#camTo').isHidden());
  await at(() => { PH.at = '192.168.1.20:8642'; }); await tick();

  const trip = (phones, more = {}) => at(([phones, more, root]) => {
    const sum = i => phones.reduce((n, p) => n + p[i], 0), got = sum(1), from = Math.max(0, got - 2);
    if (!T.sessions.some(s => s.root === root)) { T.sessions.push({ id: 300000, root, place: 0, star: false, opened: 0 }); T.shots.slice(500, 512).forEach(x => { x[2] = T.sessions.length - 1; }); T.bump(); }
    PH.trip = { name: 'Wigilia 2026', root, serial: 1000000, run: phones.some(p => p[3]) ? 'going' : got < sum(2) ? 'halted' : 'done', over: false, phones, got, total: sum(2), had: 0, skipped: 0, failed: 0, bytes: got * 5e6, last: got ? got - 1 : null,
      tape: Array.from({ length: Math.min(8, sum(2) - from) }, (_, i) => [from + i, `2026-12-24_18-0${i}-11.jpg`, from + i < got ? 'done' : from + i === got ? 'now' : 'wait']), ...more };
  }, [phones, more, ROOT + '\\Wesele\\Wigilia 2026']).then(tick);
  await trip([['iPhone', 0, 48, true]]);
  assert.equal(await at(() => cam.className), 'load tel plain');
  assert.ok(await page.locator(c('cull')).isDisabled() && await text('#camera .eye') === 'Odbieranie z telefonu iPhone');
  await trip([['iPhone', 23, 48, true], ['Android', 5, 12, true]]);
  assert.deepEqual([await text('#camera .eye'), await text('#camera h1'), await page.locator('#camera .rw').allTextContents(), await page.locator('#camera .t img').count()], ['Odbieranie z 2 telefonów', 'Wigilia 2026', ['iPhone23 z 48', 'Android5 z 12'], 2]);
  assert.ok(await page.locator('#camera .also .qr').isVisible());
  await shot('telefon-3');
  // w bibliotece widać postęp, a powrót prowadzi od razu do odbierania
  await page.click(c('back'));
  assert.equal(await text('#library [data-cam-badge]'), '28 z 60');
  await page.click(go('camera'));
  assert.equal(await text('#camera h1'), 'Wigilia 2026');
  // aparat i telefon nie działają naraz, a przełączenie nie przerywa odbierania
  await page.click(c('from:cam')); assert.equal(await text('#camera h1'), 'Wybierz aparat');
  await page.click(c('from:tel')); assert.equal(await text('#camera h1'), 'Wigilia 2026');
  // selekcja w trakcie: gdy telefon skończy, nowe zdjęcia dochodzą same
  await page.click(c('cull')); await page.waitForSelector('#strip,#stage .photo');
  assert.deepEqual((await calls('open')).at(-1), { path: ROOT + '\\Wesele\\Wigilia 2026', session: true });
  const opened = (await calls('open')).length;
  await trip([['iPhone', 48, 48, false], ['Android', 12, 12, false]], { had: 2 });
  await page.waitForFunction(n => window.calls.filter(c => c.method === 'open').length > n, opened);
  await page.waitForFunction(() => $('message').textContent.startsWith('Doszło z telefonu: 30 zdjęć'));
  await key('Escape'); await page.waitForSelector('#library .stage h1');
  await page.click(go('camera'));
  assert.ok(await text('#camera .eye') === 'Wszystko odebrane' && (await text('#camera .lead')).includes('60 zdjęć') && (await text('#camera .lead')).includes('Już wcześniej w folderze: 2.'));
  // przerwane wysyłanie i zakończenie
  await trip([['iPhone', 48, 60, false]], { skipped: 3 });
  assert.ok(await text('#camera .eye') === 'Telefon przerwał wysyłanie' && (await text('#camera .lead')).includes('Wyślij resztę'));
  await shot('telefon-4');
  await page.click(c('telend')); await tick();
  assert.ok(await text('#camera .eye') === 'Zakończono przed czasem' && (await text('#camera .lead')).includes('nie JPG: 3') && await page.locator('#camera .also').isHidden());
  await page.click(c('telmore')); await page.waitForSelector('#camera .scan .qr svg');
  assert.ok(await page.inputValue('#camName') !== 'Wigilia 2026' && await at(() => PH.on));
  // wyjście bez zdjęć zamyka serwer
  await key('Escape'); await tick();
  assert.equal(await at(() => PH.on), false);
  // aparat zajmuje sieć: telefon czeka, a po rozłączeniu kod pojawia się sam
  await at(() => { IM.from = 'cam'; }); await page.click(go('camera')); await page.click(c('connect')); await at(() => { K.phase = 'on'; K.link = 5; K.seen = 216; }); await tick();
  await page.click(c('from:tel')); await tick();
  assert.equal(await text('#camera h1'), 'Najpierw rozłącz aparat');
  await page.click(c('leave')); await page.waitForSelector('#camera .scan .qr svg');
  // najmniejsze okno
  await page.setViewportSize({ width: 900, height: 600 });
  const fits = async what => { await page.waitForTimeout(150); assert.deepEqual(await at(() => [...document.querySelectorAll('#camera :is(button,h1,h2,input,p,.qr,.how)')].filter(e => e.checkVisibility() && !e.closest('.pickl,.ctape,.shade')).filter(e => { const r = e.getBoundingClientRect(), o = [...document.querySelectorAll('#camTo,#camera .chead')].some(x => x.checkVisibility() && !x.contains(e) && (b => r.left < b.right - 1 && r.right > b.left + 1 && r.top < b.bottom - 1 && r.bottom > b.top + 1)(x.getBoundingClientRect())); return r.width && (o || r.left < -1 || r.right > innerWidth + 1 || r.top < -1 || r.bottom > innerHeight + 1); }).map(e => e.className || e.tagName + e.textContent)), [], what); };
  await page.click(c('typed')); await tick(); await shot('telefon-male-1'); await fits('kod');
  await trip([['iPhone', 23, 48, true], ['Android', 5, 12, true], ['Android 2', 1, 12, true]]); await shot('telefon-male-2'); await fits('odbieranie');
  await t.end();
}
/** 30 tysięcy zdjęć: w oknie jest tylko to, co widać, a przewijanie nie przycina. */
async function many(browser) {
  const t = await start(browser, 'many'), { page, key, at, shot } = t;
  await page.waitForSelector('#library .stage h1', { timeout: 15000 });
  await key('2');
  await page.waitForSelector('#library .ph');
  await shot('duzo');
  const cost = await at(async () => {
    const out = {}, time = (n, f) => { const s = performance.now(); f(); out[n] = Math.round(performance.now() - s); };
    time('rysowanie', renderLib);
    time('filtr', () => { B.f = { fav: '1' }; renderLib(); });
    time('bez filtra', () => { B.f = {}; renderLib(); });
    time('wszystkie', () => { ACTS.all(); renderLib(); });
    B.picked.clear(); renderLib();
    let worst = 0;
    for (let i = 1; i <= 40; i++) { scroller.scrollTop = scroller.scrollHeight * i / 40; const s = performance.now(); fill(); worst = Math.max(worst, performance.now() - s); await new Promise(requestAnimationFrame); }
    return { ...out, przewijanie: Math.round(worst), kafelki: document.querySelectorAll('#library .ph').length };
  });
  console.log('30 000 zdjęć, w ms:', JSON.stringify(cost));
  assert.ok(cost.kafelki < 200 && Object.values(cost).every(v => v < 1000));
  await key('1');
  await page.click(go('layout:wall')); await shot('duzo-os');
  await t.end();
}

/** Oryginał i jego kopie na ścianie zdjęć: wspólna ramka z ogniwem albo stos. */
async function versions(browser) {
  const t = await start(browser, ''), { page, key, text, at, shot } = t;
  await page.waitForSelector('#library .stage h1');
  // w „Urodzinach Zosi” są dwie kopie pierwszego zdjęcia i jedna piątego
  await at(() => {
    const first = T.shots.findIndex(x => x[2] === 1), add = (n, name, score) => { const x = [...T.shots[first + n]]; x[0] = T.shots.length + 1; x[1] += name; x[7] = null; x[8] = false; x[9] = score; x[11] = 1; x[12] = 0; x[10] = 1e7; T.shots.push(x); };
    T.shots[first][9] = 71; T.shots[first + 4][9] = 66;
    add(0, '_kadr', 72); add(0, '_korekta', 74); add(4, '_korekta', 60); T.bump(); return again();
  });
  await page.waitForFunction(() => B.photos.some(p => p.name === 'DSCF1004_korekta'));
  const rows = () => at(() => B.groups.find(g => g.s.id === 100001).view.slice(0, 8).map(p => p.name)), box = s => page.locator(s).first().boundingBox();
  await at(() => { ACTS.see(100001); });
  await page.waitForSelector('#library .knotat');
  assert.deepEqual(await rows(), ['DSCF1000', 'DSCF1000_kadr', 'DSCF1000_korekta', 'DSCF1001', 'DSCF1002', 'DSCF1003', 'DSCF1004', 'DSCF1004_korekta']);
  assert.deepEqual(await page.locator('#library .lab').allTextContents(), ['Oryginał 71', 'Kadr 72+1', 'Korekta 74+3', 'Oryginał 66', 'Korekta 60−6']);
  assert.deepEqual([await page.locator('.kinplate').count(), await page.locator('.knotat').count()], [2, 3]);
  // ogniwo leży dokładnie na styku zdjęć
  const [a, b, k] = [await box('.ph:has(.lab)'), await page.locator('.ph:has(.lab)').nth(1).boundingBox(), await box('.knotat .knot')];
  assert.ok(Math.abs(k.x + k.width / 2 - (a.x + a.width + b.x) / 2) < 1.5, 'ogniwo nie jest na styku');
  await shot('wersje');
  await page.locator('.knotat .knot').first().click();
  assert.deepEqual((await rows()).slice(0, 3), ['DSCF1000_korekta', 'DSCF1001', 'DSCF1002']);
  assert.equal(await page.locator('.ph.pile').count(), 1);
  // przełącznik zmienia zdjęcie na wierzchu, a zaznaczenie obejmuje cały stos
  await page.locator('.ph.pile .vers button').first().click();
  assert.equal((await rows())[0], 'DSCF1000');
  await page.locator('.ph.pile').hover();
  await page.locator('.ph.pile .ck').click();
  assert.equal(await at(() => B.picked.size), 3);
  await shot('wersje-stos');
  await page.locator('.ph.pile .ck').click();
  assert.equal(await at(() => B.picked.size), 0);
  // duży podgląd: jeden stos to jedno miejsce na liście
  await page.locator('.ph.pile .hit').click({ position: { x: 90, y: 90 } });
  await page.click('#look .vers button:nth-child(3)');
  assert.deepEqual(await at(() => [B.byId.get(B.look.id).name, B.look.list.length === B.line.length]), ['DSCF1000_korekta', true]);
  await shot('wersje-podglad');
  await key('ArrowRight');
  assert.equal(await at(() => B.byId.get(B.look.id).name), 'DSCF1001');
  await key('ArrowLeft'); await key('Escape');
  await page.waitForFunction(() => !B.look && B.line.some(p => p.name === 'DSCF1000_korekta'));
  assert.equal((await rows())[0], 'DSCF1000_korekta');
  // zwiń i rozwiń wszystko; wybór jest zapisany
  const all = async name => { await page.click('[data-a="menu:versions"]'); await shot('wersje-menu'); await page.click(`#library .pop >> text=${name}`); };
  await all('Zwiń wszystko');
  assert.deepEqual(await rows(), ['DSCF1000_korekta', 'DSCF1001', 'DSCF1002', 'DSCF1003', 'DSCF1004_korekta', 'DSCF1005', 'DSCF1006', 'DSCF1007']);
  assert.equal(await at(() => JSON.parse(localStorage.getItem('versions')).all), true);
  await page.locator('.ph.pile .pilebtn').first().click();
  assert.equal(await page.locator('.kinplate').count(), 1);
  await all('Rozwiń wszystko');
  assert.deepEqual([await page.locator('.kinplate').count(), await page.locator('.ph.pile').count()], [2, 0]);
  // tylko oryginały albo tylko korekty: znacznik zostaje na pasku, a liczby zgadzają się z listą
  const everything = await at(() => B.photos.map(p => p.name)), copies = everything.filter(n => /_(kadr|korekta|znak)/.test(n)), before = await rows();
  await page.click('[data-a="menu:versions"]'); await menuFits(page, 'wersji');
  assert.deepEqual(await page.locator('#library .pop [data-a*=kind] em, #library .pop [data-a^="only:"] em').allTextContents(), [everything.length, everything.length - copies.length, copies.length].map(String));
  await key('Escape');
  const listed = () => at(() => B.line.map(p => p.name).sort());
  await all('Tylko oryginały'); await shot('wersje-oryginaly');
  assert.deepEqual([await listed(), await page.locator('.kinplate,.ph.pile').count(), await text('[data-a="menu:versions"]')], [everything.filter(n => !copies.includes(n)).sort(), 0, 'Tylko oryginały']);
  await all('Tylko korekty'); await shot('wersje-korekty');
  assert.deepEqual(await listed(), [...copies].sort());
  await page.click(go('unfilter:kind'));
  assert.deepEqual(await rows(), before);
  await page.click(go('layout:wall')); await at(() => ACTS.see(100001)); await page.waitForSelector('#library .knotat'); await shot('wersje-os');
  await page.locator('.knotat .knot').first().click(); await shot('wersje-os-stos');
  // w najmniejszym oknie wszystko się mieści
  await page.setViewportSize({ width: 900, height: 600 });
  for (const l of ['wall', 'scene']) {
    await page.click(go('layout:' + l)); await at(() => ACTS.see(100001)); await page.waitForSelector('#library .ph.pile'); await shot('wersje-male-' + l);
    assert.deepEqual(await at(() => [...document.querySelectorAll('#library :is(.low,.head2) button, #library .ph .vers button[aria-pressed=true] b')].filter(e => { const r = e.getBoundingClientRect(), t = e.closest('.ph')?.getBoundingClientRect(); return r.left < 0 || r.right > innerWidth || t && r.right > t.right; }).map(e => e.textContent)), []);
  }
  // lista odrzuconych zostaje po jednym pliku
  await at(() => { T.shots.find(x => x[1] === 'DSCF1000_kadr')[7] = 'drop'; T.bump(); return again(); });
  await page.waitForFunction(() => B.drops.some(p => p.name === 'DSCF1000_kadr'));
  await key('4');
  assert.ok(await at(() => B.line.length === B.drops.length && !B.kin.size));
  await t.end();
}

/** Katalog główny, usuwanie RAW-ów jednej sesji i kopia danych. */
/** Kolaż od zaznaczenia do zapisu, a potem poprawianie gotowego. */
async function collage(browser) {
  const t = await start(browser, 'normal'), { page, at, calls, key, shot, text } = t, k = v => page.locator(`#collage [data-k="${v}"]`), settled = () => page.waitForFunction(() => KO && !KO.asked.size && KO.prints.every(q => document.querySelector(`[data-key="${q.key}"] img`).className === ''));
  const spot = () => at(() => KO.prints.map(q => [q.p.id, +q.x.toFixed(3), +q.y.toFixed(3), +q.size.toFixed(3), q.turn]));
  await key('2');
  await at(() => { for (const id of [1, 3, 5, 6, 9]) B.picked.add(id); renderLib(); });
  await shot('kolaz-zaznaczone');
  await page.click('[data-a="collage"]');
  await settled();
  await shot('kolaz');
  // wszystkie odbitki leżą na kartce w całości, dla każdego układu i kształtu
  const off = await at(() => {
    const bad = [], old = KO.layout;
    for (const kind of Object.keys(LAYOUTS)) for (const ratio of [4 / 3, 1, 3 / 4, 16 / 9]) for (const n of [1, 2, 3, 5, 8, 13, 24, 60]) for (const seed of [1, 7]) for (const v of [0, .5, 1]) {
      const shapes = Array.from({ length: n }, (_, i) => [.83, 1.5, .667][i % 3]), [W, H] = paperOf(ratio);
      spreadOut(kind, shapes, ratio, { size: v, over: v, gap: v, turn: v }, seed).forEach((s, i) => { const [x, y] = halfOf(shapes[i], s.size, s.turn); if (!(s.size > .02) || s.x * W - x < -.001 || s.x * W + x > W + .001 || s.y * H - y < -.001 || s.y * H + y > H + .001) bad.push([kind, ratio, n, v, s.x, s.y, s.size]); });
    }
    return [bad.length, bad[0] ?? null, [...new Set(bad.map(x => x[0]))].join(), old];
  });
  assert.deepEqual(off, [0, null, '', 'scatter']);
  // suwak, cofanie i inny układ
  const first = await spot();
  await page.locator('#k-size').fill('0.9');
  assert.ok((await spot())[0][3] > first[0][3]);
  await key('Control+z');
  assert.deepEqual(await spot(), first);
  for (const v of ['grid', 'row', 'hero', 'pile']) { await k('layout:' + v).click(); await settled(); await shot('kolaz-' + v); }
  await k('layout:scatter').click();
  // przesunięcie myszą zostaje także po ruchu suwakiem, a „Rozłóż inaczej” je zdejmuje
  const grab = async (dx, dy, from) => { const b = await page.locator(from).boundingBox(), x = b.x + b.width / 2, y = b.y + b.height / 2; await page.mouse.move(x, y); await page.mouse.down(); await page.mouse.move(x + dx / 2, y + dy / 2); await page.mouse.move(x + dx, y + dy); await page.mouse.up(); };
  const top = await at(() => KO.prints.at(-1).key), before = await spot();
  await grab(-60, -40, `[data-key="${top}"]`);
  const after = await spot();
  assert.ok(after.at(-1)[1] < before.at(-1)[1] - .04 && after.at(-1)[2] < before.at(-1)[2] - .04);
  assert.deepEqual(after.slice(0, -1), before.slice(0, -1));
  await settled(); await shot('kolaz-zdjecie');
  await page.locator('.kGrip b').hover(); await page.mouse.down(); await page.mouse.move(900, 300, { steps: 3 }); await page.mouse.up();
  assert.notEqual((await spot()).at(-1)[4], after.at(-1)[4]);
  await grab(40, 40, '[data-corner="1 1"]');
  assert.ok((await spot()).at(-1)[3] > after.at(-1)[3]);
  // odbitka, kolejność, kadr
  await k('frame:print').click();
  assert.deepEqual(await at(() => [curPrint().frame, curPrint().ratio]), ['print', null]);
  await k('low').click();
  assert.equal(await at(() => KO.prints[0].key), top);
  await k('top').click(); await k('ratio:Kwadrat').count(); await k('crop').click();
  await k('ratio:Kwadrat').click(); await settled(); await shot('kolaz-kadr');
  const mid = await at(() => curPrint().at);
  await grab(30, 0, `[data-key="${top}"]`);
  assert.ok(await at(old => curPrint().at[0] < old && curPrint().ratio === 1, mid[0]));
  await key('Escape'); assert.equal(await at(() => KO.crop), false);
  await key('Delete'); assert.equal(await at(() => KO.prints.length), 4);
  await key('Control+z'); assert.equal(await at(() => KO.prints.length), 5);
  // inne zdjęcie i dokładanie
  await k('tab:photos').click(); await shot('kolaz-zdjecia');
  await k('add').first().click();
  await page.locator('#kolPickList [data-p]').nth(7).click(); await page.locator('#kolPickList [data-p]').nth(8).click();
  await shot('kolaz-dodaj');
  await page.click('#kolPickGo');
  assert.equal(await at(() => KO.prints.length), 7);
  await k('tab:frames').click(); await k('frames:deckle').click(); await settled(); await shot('kolaz-odbitki');
  await k('frames:instant').click();
  // tła
  await k('tab:ground').click(); await settled(); await shot('kolaz-tlo');
  await k('ground:cream').click(); await k('worn:1').click();
  assert.deepEqual(await at(() => KO.ground), { kind: 'card', card: 'cream', own: 0, old: true });
  await k('ground:color').click(); await k('tint:#c9533f').click();
  assert.deepEqual(await at(() => KO.ground.rgb), [201, 83, 63]);
  await settled(); await shot('kolaz-kolor');
  await k('pipe').click(); await page.locator(`[data-key="${top}"]`).click();
  assert.notDeepEqual(await at(() => KO.ground.rgb), [201, 83, 63]);
  assert.equal(await at(() => KO.pipe), false);
  await k('ground:clear').click(); await settled(); await shot('kolaz-przezroczysty');
  // przezroczysty idzie na pulpit jako PNG, a w sesji tło jest białe
  await k('save').click();
  assert.deepEqual(await at(() => [KS.to, KS.kind]), ['desktop', 'png']);
  await page.click('[data-to=session]');
  assert.match(await text('#kolText'), /tło będzie białe/);
  assert.ok(await page.locator('#kolKind [data-kind=png]').isDisabled());
  await shot('kolaz-zapis');
  await page.click('[data-to=other]');
  assert.ok(await page.locator('#kolGo').isDisabled());
  await shot('kolaz-zapis-inna');
  await page.click('#kolNew'); await page.fill('#kolFolder', 'Nowe kolaże');
  assert.ok(!await page.locator('#kolGo').isDisabled());
  await page.click('[data-to=folder]');
  assert.equal(await at(() => KS.to), 'other');
  await at(() => { window.chosen = 'D:\\Wydruki'; });
  await page.click('[data-to=folder]');
  await page.waitForFunction(() => KS.to === 'folder');
  await page.click('#kolClip');
  await page.waitForFunction(() => KS.said.includes('w schowku'));
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !KS);
  await k('ground:cardboard').click();
  await k('save').click();
  assert.equal(await text('#kolSize'), '6000 × 4500 px, wydruk do 50 × 38 cm');
  assert.equal(await page.inputValue('#kolName'), 'Kolaż, Ania i Marek');
  // błąd zostawia okno otwarte
  await at(() => { window.failNext = 'collage_save'; });
  await page.click('#kolGo');
  await page.waitForFunction(() => KS.said.includes('test błędu'));
  await page.click('#kolGo');
  await page.waitForFunction(() => !KO);
  const o = (await calls('collage_save')).at(-1).order;
  assert.deepEqual([o.aim, o.kind, o.side, o.ids.length, o.collage.prints.length], [{ to: 'session', id: 100000 }, 'jpg', 6000, 7, 7]);
  assert.equal(new Set(o.collage.prints.map(p => p.slot)).size, 7);
  assert.equal((await calls('collage_close')).length, 1);
  await page.waitForFunction(() => B.photos.some(p => p.collage));
  await shot('kolaz-zapisany');
  await page.click('[data-a=showsent]');
  await page.waitForFunction(() => B.look);
  await shot('kolaz-podglad');
  // poprawianie: wszystko leży tak, jak było, a brakujące zdjęcie jest nazwane
  await page.click('[data-l=collage]');
  await settled();
  const again = await spot(), was = o.collage.prints.map((p, i) => [o.ids[i], +p.x.toFixed(3), +p.y.toFixed(3), +p.size.toFixed(3), p.turn]);
  assert.deepEqual(again, was);
  await page.locator('#k-shade').fill('0.6');
  assert.deepEqual(await spot(), was);
  await k('save').click();
  assert.equal(await at(() => KS.to), 'replace');
  await shot('kolaz-popraw');
  await page.keyboard.press('Escape'); await page.waitForFunction(() => !KS);
  await key('Escape');
  await page.locator('#ask').waitFor(); await page.click('#askYes'); await page.waitForFunction(() => !KO);
  await at(() => { window.missing = 0; reopenCollage(B.photos.find(p => p.collage)); });
  await page.waitForFunction(() => KO);
  assert.match(await at(() => KO.said), /Nie ma już zdjęcia: DSCF/);
  assert.equal(await at(() => KO.prints.length), 6);
  await key('Escape'); await page.waitForFunction(() => !KO);
  await at(() => { window.broken = 'Ten kolaż zmieniono w innym programie.'; reopenCollage(B.photos.find(p => p.collage)); });
  await page.waitForFunction(() => S.note.includes('innym programie'));
  // z „Więcej” na scenie i najmniejsze okno
  await page.setViewportSize({ width: 960, height: 640 });
  await at(() => { S.note = ''; note(); B.look && look.close(); B.view = 'sessions'; B.layout = 'scene'; B.sel = 100000; renderLib(); collageFrom(B.sessions[0]); });
  for (const i of [0, 1, 2, 3]) await page.locator('#kolPickList [data-p]').nth(i).click();
  await page.click('#kolPickGo'); await settled(); await shot('kolaz-male');
  assert.ok(await at(() => { const r = document.querySelector('#collage [data-k=save]').getBoundingClientRect(); return r.bottom <= innerHeight && r.right <= innerWidth; }));
  await k('save').click(); await shot('kolaz-zapis-male');
  await t.end();
}
async function settings(browser) {
  const t = await start(browser, 'normal'), { page, key, text, at, calls, shot } = t;
  await page.waitForSelector('#library .stage h1');
  // RAW-y sesji: 340 zdjęć, z tego 27 „Do edycji”, a dwa RAW-y nie mają JPG
  await at(() => { for (const x of T.shots.filter(x => x[2] === 0).slice(-2)) Object.assign(x, { 11: 2, 12: 0 }); T.bump(); return again(); });
  const asked = async () => { await page.waitForSelector('#ask[open]'); return text('#askText'); };
  // na scenie usuwanie jest pod „Więcej”
  const pickMore = async a => { await page.click(go('menu:stage')); await page.click(go(a)); };
  await spare(page, { at, calls, shot, pickMore });
  await pickMore('raws:100000');
  const said = await asked(), n = await at(() => B.sessions[0].raws.length);
  assert.ok(said.includes('Ania i Marek') && said.includes(`${n} plik`) && said.includes('„Do edycji” (27)') && said.includes('RAW-y bez JPG (2)'), said);
  assert.equal(n, 340 - 27 - 2);
  await shot('raw-pytanie');
  // Esc i Anuluj niczego nie ruszają, a skróty biblioteki pod oknem nie działają
  await key('2'); await key('Escape');
  await page.waitForSelector('#ask:not([open])', { state: 'attached' });
  await pickMore('raws:100000'); await asked(); await page.click('#askNo');
  assert.deepEqual([(await calls('library_purge_raws')).length, await at(() => B.view)], [0, 'sessions']);
  await pickMore('raws:100000'); await asked(); await page.click('#askYes');
  await page.waitForSelector('#library .slot');
  assert.equal((await calls('library_purge_raws'))[0].ids.length, n);
  assert.ok((await text('#library .slot')).startsWith(`W Koszu Windows: ${n} plik`));
  await page.click(go('menu:stage')); await page.waitForSelector(go('whole:100000')); assert.equal(await page.locator(go('raws:100000')).count(), 0); await key('Escape');
  await shot('raw-usuniete');
  await page.evaluate(() => { B.restorable = true; renderLib(); });
  await page.click(go('unbin'));
  await page.waitForFunction(() => rawsOf(session(100000)));
  assert.equal(await page.locator('#library .slot').count(), 0);
  // ten sam przycisk przy sesji na liście zdjęć, także w najmniejszym oknie
  for (const [w, h] of [[1440, 900], [900, 600]]) for (const l of ['scene', 'wall']) {
    await page.setViewportSize({ width: w, height: h });
    await at(l => { B.layout = l; ACTS.see(100001); }, l);
    await page.waitForSelector(go('raws:100001'));
    await shot(`raw-${l}-${w}`);
    assert.ok(await page.locator(go('raws:100001')).evaluate(e => { const a = e.getBoundingClientRect(), b = e.parentNode.querySelector('[data-a^=many]').getBoundingClientRect(); return a.right <= innerWidth && (a.left >= b.right || a.top >= b.bottom - 9); }));
    assert.ok(await page.locator(go('whole:100001')).evaluate(e => { const a = e.getBoundingClientRect(), b = e.previousElementSibling.getBoundingClientRect(), h = e.parentNode.querySelector('h2').getBoundingClientRect(); return a.right <= innerWidth && a.left >= b.right && h.right <= e.parentNode.querySelector('.many').getBoundingClientRect().left; }), `nagłówek ${l} ${w}`);
    await at(() => { B.view = 'sessions'; renderLib(); });
    if (l === 'scene') { await shot('raw-scena-' + w); assert.ok(await page.locator('#library .acts').evaluate(e => e.scrollWidth <= e.clientWidth && e.getBoundingClientRect().right <= innerWidth)); }
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  await at(() => { B.layout = 'scene'; renderLib(); });

  // cała sesja: najpierw ostrzeżenie, potem Kosz i „Cofnij”
  const last = async m => (await calls(m)).at(-1), whole = 'whole:100001';
  await at(() => { ACTS.sel(100001); renderLib(); });
  await pickMore(whole);
  const warned = await asked(), own = await at(() => { const p = B.sessions.find(s => s.id === 100001).photos, n = f => p.filter(f).length; return [p.length, n(x => x.mark === 'keep'), n(x => x.mark === 'edit'), n(x => x.fav)]; });
  assert.ok(warned.includes('Urodziny Zosi') && warned.includes(`${own[0]} uję`) && warned.includes(`„Zostaje” (${own[1]}), „Do edycji” (${own[2]}) i ulubione (${own[3]})`) && warned.includes('Pusty folder zniknie'), warned);
  assert.deepEqual([await page.locator('#askText .hot').count(), await at(() => document.activeElement.id)], [1, 'askNo']);
  await shot('sesja-pytanie');
  // Enter na otwartym pytaniu to „Anuluj”, tak samo Esc
  await key('Enter'); await page.waitForSelector('#ask:not([open])', { state: 'attached' });
  await pickMore(whole); await asked(); await key('Escape'); await page.waitForSelector('#ask:not([open])', { state: 'attached' });
  assert.equal(await last('library_purge_session'), undefined);
  await at(() => { window.whole = { crowded: true, others: 3, inner: 2, folder: false }; });
  await pickMore(whole);
  const more = await asked();
  assert.ok(more.includes('na stałe najstarsze') && more.includes('Zostaną: inne pliki z tego folderu (3) i sesje w podfolderach (2)') && !more.includes('Pusty folder'), more);
  await shot('sesja-ostrzezenia');
  // sesja zmieniona, gdy pytanie było otwarte, zostaje
  await at(() => { window.whole = { size: 1 }; });
  await page.click('#askYes'); await page.waitForFunction(() => document.querySelector('#message').textContent.includes('Sesja zmieniła się'));
  assert.ok(await at(() => B.sessions.some(s => s.id === 100001)));
  await page.click('#dismiss');
  await at(() => { window.whole = null; });
  await pickMore(whole); await asked(); await page.click('#askYes');
  await page.waitForFunction(() => !B.sessions.some(s => s.id === 100001));
  assert.ok((await text('#library .slot')).startsWith('Sesja „Urodziny Zosi” jest w Koszu Windows'));
  await page.evaluate(() => { B.restorable = true; renderLib(); }); await shot('sesja-usunieta');
  assert.ok((await text('#library .slot')).includes('Cofnij'));
  await page.click(go('unbin'));
  await page.waitForFunction(() => B.sessions.some(s => s.id === 100001));
  assert.equal(await at(() => B.sessions.find(s => s.id === 100001).photos.length), own[0]);

  // katalog główny jest domyślnym miejscem nowych sesji
  const main = 'D:\\Foto';
  await at(p => { ACTS.tools(); window.picked = p; }, main);
  await page.click('#places [data-main="1"]');
  await page.waitForFunction(p => B.main === p, main);
  assert.deepEqual((await calls('library_main')).at(-1), { path: main });
  assert.ok((await text('#places')).includes(main));
  await shot('ustawienia');
  await at(() => { options(false); B.picked.add(1); renderLib(); openInto(); });
  assert.equal(await page.locator('#intoPlaces [aria-pressed=true]').getAttribute('data-into'), main);
  await page.click('#intoCancel');
  await page.click(go('none'));
  await page.click(go('camera'));
  assert.equal(await page.locator('#camPlaces [aria-pressed=true]').getAttribute('data-into'), main);
  await at(() => { camClose(); ACTS.tools(); });
  await page.click('#places [data-main=""]');
  await page.waitForFunction(() => B.main === null);
  // rezygnacja w oknie wyboru niczego nie zmienia
  await at(() => { window.picked = null; });
  await page.click('#places [data-main="1"]');
  assert.equal((await calls('library_main')).length, 2);

  // kopia danych
  await at(() => { localStorage.setItem('settings', '{"level":0}'); window.target = 'D:\\kopia.json'; });
  await page.click('#copySave');
  await page.waitForFunction(() => S.note.includes('D:\\kopia.json'));
  const save = (await calls('backup_save'))[0];
  assert.match(save.name, /^PhotoSelector-kopia-\d{4}-\d\d-\d\d\.json$/);
  assert.equal(save.settings.settings, '{"level":0}');
  assert.ok(!('version' in save.settings));
  await page.click('#copyLoad');
  assert.ok(await page.locator('#ask').isHidden());
  await at(() => { window.savedCopy = { time: 1798000000, version: '0.4.0', places: ['C:\\Zdjęcia'], marked: 120, hearts: 7 }; });
  await page.click('#copyLoad');
  assert.ok((await asked()).includes('Oznaczone zdjęcia: 120, ulubione: 7, foldery: 1'));
  await shot('kopia-pytanie');
  await page.click('#askNo');
  assert.equal((await calls('backup_load')).length, 0);
  await at(() => { ACTS.tools(); window.old = true; });
  await page.click('#copyLoad'); await asked(); await page.click('#askYes');
  await page.waitForFunction(() => !window.old && typeof B !== 'undefined' && B.ready && S.note);
  assert.ok((await at(() => S.note)).includes('przed.json'));
  assert.deepEqual(await at(() => [S.level, S.show, B.layout, sessionStorage.getItem('note')]), [2, 'all', 'wall', null]);
  await t.end();
}

async function ai(browser) {
  const t = await start(browser, 'normal'), { page, at, calls, key, shot, text } = t, last = async n => (await calls(n)).at(-1)?.args ?? (await calls(n)).at(-1);
  // zwykły użytkownik niczego nie widzi, a program o nic nie pyta
  await at(() => { B.layout = 'scene'; B.sel = 100000; B.menu = 'stage'; renderLib(); });
  assert.equal(await page.locator('[data-a^="airate"]').count(), 0);
  assert.equal((await calls('ai_state')).length, 0);
  await at(() => { B.menu = ''; renderLib(); options(true); });
  assert.ok(await page.locator('#dev').isHidden());
  // licznik zeruje się po 4 s przerwy, więc zajęty komputer nie może rozdzielać kliknięć
  const taps = n => page.evaluate(n => { for (let i = 0; i < n; i++) document.getElementById('versionRow').click(); }, n);
  await page.click('#versionRow'); await taps(3);
  assert.equal(await text('#versionMore'), 'Jeszcze 3 kliknięcia do trybu programisty');
  await page.locator('#versionRow').scrollIntoViewIfNeeded(); await shot('ai-klikniecia');
  await taps(3);
  await page.locator('#ask').waitFor(); await shot('ai-pytanie');
  await page.click('#askNo'); assert.ok(await page.locator('#dev').isHidden());
  await at(() => options(true));
  await taps(7);
  await page.click('#askYes'); await page.locator('#devParts').waitFor();
  assert.equal(await text('#devDir'), 'PhotoSelector\\ai');
  await at(() => { const i = document.getElementById('devFive'); i.value = 35; i.dispatchEvent(new Event('input')); i.dispatchEvent(new Event('change')); });
  await page.waitForFunction(() => AIF.state.setup.five === 35);
  assert.deepEqual(await last('ai_setup'), { five: 35, week: 10, model: 'haiku', effort: 'medium' });
  await shot('ai-ustawienia');
  await tellsAll(page, '#dev', ['claude', 'folder', 'five', 'week']); assert.ok(await page.isChecked('#devUse'));
  await at(() => { options(false); });

  // zadanie do oceny
  await page.click('[data-a="menu:stage"]'); await tellsAll(page, '#library .pop', ['rate', 'pick', 'rework']); await page.hover('[data-about=pick]'); await shot('ai-menu');
  // najdłuższe menu: są już wyniki wszystkich trzech zadań
  await at(() => { window.jobs = AI.state.jobs; AI.state.jobs = ['ocena', 'wybor', 'przerobka'].map((kind, i) => ({ id: 'm' + i, kind, sid: 100000, ready: 128, total: 128 })); renderLib(); });
  for (const [width, height] of [[1440, 900], [1920, 1080], [1280, 720], [1000, 640]]) { await page.setViewportSize({ width, height }); await menuFits(page, 'sesji'); await shot('ai-menu-' + width); }
  await page.setViewportSize({ width: 1440, height: 900 }); await at(() => { AI.state.jobs = window.jobs; renderLib(); });
  await page.click('[data-a^="airate"]');
  await page.locator('#aiTask .rules b').first().waitFor();
  assert.ok((await text('#aiFoot')).includes('35% limitu 5 godzin'));
  assert.ok(await page.locator('#about').isHidden()); await tellsAll(page, '#aiTask', ['rate', 'eye', 'model', 'effort', 'log', 'rules']);
  await page.hover('#aiTask [data-about=eye]'); await shot('ai-ocena');
  await page.click('#aiTask [data-scope=fav]'); await page.click('#aiTask [data-model=sonnet]'); await page.click('#aiTask [data-effort=low]');
  assert.equal(await page.locator('#aiTask [data-eye=world]').getAttribute('aria-pressed'), 'true');
  await page.click('#aiTask [data-eye=street]'); assert.ok((await text('#aiLeft')).includes('Ułamek sekundy'));
  const favs = await at(() => forAi(AI.task).length);
  assert.ok(favs > 0 && (await text('#aiGo')).includes(String(favs)));
  await page.click('#aiTask [data-do=rules]'); assert.deepEqual(await last('ai_open'), { what: 'rules' });
  await at(() => { window.failNext = 'ai_prepare'; }); await page.click('#aiGo');
  await page.locator('#aiSaid').waitFor(); assert.ok((await text('#aiSaid')).includes('test błędu'));
  await page.click('#aiGo'); await page.locator('#aiDone').waitFor();
  const o = (await last('ai_prepare')).order;
  assert.deepEqual([o.kind, o.model, o.effort, o.eye, o.words, o.ids.length], ['ocena', 'sonnet', 'low', 'street', '', favs]);
  await shot('ai-gotowe');
  await at(() => { Object.defineProperty(navigator, 'clipboard', { value: { writeText: async t => { window.copied = t; } }, configurable: true }); });
  await page.click('#aiTask [data-copy=start]'); assert.equal(await at(() => window.copied), 'cd "C:\\Users\\ja\\PhotoSelector\\ai"\nclaude');
  await page.click('#aiTask [data-copy=cmd]'); assert.equal(await at(() => window.copied), '/ocena-zdjec');
  await page.click('#aiGo'); assert.ok(await page.locator('#aiTask').isHidden());

  // odpowiedzi przychodzą porcjami, a komunikat jest dopiero na końcu
  const says = [[91, 38], [74, 78], [44, 52], [66, 70], [83, 84], [35, 30]], why = ['Twarz jest lekko poruszona, ostra jest dopiero trawa za nią. Światło jest dobre, bez przepaleń.', 'Ciemne niebo jest zamierzone, gwiazdy są czyste.', 'Mało szczegółów <b>i</b> spokojny kadr.', 'Pomost ginie w cieniu.', 'Dobre światło.', 'Całość jest poruszona.'];
  const story = 'Śmiech w biegu, złapany w ułamku sekundy, i to on niesie całe zdjęcie. Rozmyte ręce i trawa dają poczucie pędu, więc patrzy się na nie jak na kadr z filmu. Ciepłe światło zza pleców oddziela postać od tła. Szkoda tylko jasnej plamy z lewej, bo na chwilę zabiera uwagę.';
  const answer = n => at(([n, says, why, story]) => { const j = AIF.jobs.find(j => j.kind === 'ocena'); AIF.rows[j.id] = j.ids.slice(0, n).map((id, i) => ({ nr: i + 1, id, name: 'DSCF' + (1000 + id), program: i === 5 ? null : { razem: 50 + i, ostrosc: 48, ekspozycja: 41 }, photo: i === 6 ? null : says[i % 6][0], story: i === 6 ? '' : story, tech: says[i % 6][1], reason: why[i % 6], fixes: i % 3 ? [] : [{ co: 'kadr', rada: 'Przytnij z lewej, żeby zniknęła jasna plama.' }, { co: 'ekspozycja', rada: 'Rozjaśnij same cienie, bo twarz jest odrobinę za ciemna.' }], mine: [null, null, null] })); return loadAi(); }, [n, says, why, story]);
  await answer(4); assert.ok(!await at(() => B.sent));
  await answer(favs); assert.ok((await at(() => B.sent.text)).startsWith('Oceny AI do sesji „Ania i Marek” są gotowe'));
  await shot('ai-komunikat');
  await page.click('[data-a=showsent]'); await page.locator('#aiPage.ocena').waitFor();
  const order = f => at(f => [...document.querySelectorAll('#aiPage .row[data-nr]')].map(r => { const x = AI.page.rows.find(y => y.nr === +r.dataset.nr); return f === 'photo' ? x.photo ?? x.tech : Math.abs(x.tech - x.program.razem); }), f);
  const best = await order('photo'); assert.equal(best.length, favs); assert.deepEqual(best, [...best].sort((a, b) => b - a));
  assert.ok((await text('#aiPage main .ends')).includes('okiem: Ulica')); assert.equal(await page.locator('#aiPage section p i').count(), 0);
  // podsumowanie przychodzi po ocenach i pokazuje przykłady
  assert.ok((await text('#aiPage aside')).includes('/ocena-zdjec'));
  await at(() => { const j = AIF.jobs.find(j => j.kind === 'ocena'), work = [['Krótszy czas przy ruchu', 'Biegnące dzieci są poruszone przy 1/60 s. Ustaw co najmniej 1/500 s, a aparat niech sam podniesie ISO.', [1, 2, 3]], ['Światło na twarzy', 'Przy zdjęciach pod słońce dodaj 1 EV korekty albo ustaw ekspozycję na twarz.', [4, 1]]]; AIF.lesson[j.id] = { good: 'Ostrość na oczach siedzi prawie zawsze.', work: work.map(([topic, advice, photos]) => ({ topic, advice, photos })), ids: Object.fromEntries(j.ids.slice(0, 4).map((id, i) => [i + 1, id])) }; dispatchEvent(new Event('focus')); });
  await page.locator('#aiPage aside .entry').nth(1).waitFor(); assert.equal(await page.locator('#aiPage aside .see img').count(), 5);
  // kciuk do każdej części osobno
  await page.locator('#aiPage [data-mine="photo:1"]').nth(0).click(); await page.locator('#aiPage [data-mine="tech:0"]').nth(0).click();
  assert.deepEqual((await calls('ai_mark')).map(c => [c.part, c.good]), [['photo', true], ['tech', false]]); assert.ok((await text('#aiPage aside')).includes('trafne: 1, nietrafne: 1'));
  await page.waitForFunction(() => [...document.querySelectorAll('#aiPage main .see img')].slice(0, 2).every(i => i.naturalWidth)); await shot('ai-oceny');
  await page.locator('#aiPage [data-mine="photo:1"]').nth(0).click(); assert.equal((await last('ai_mark')).good, null);
  // wiersze poza ekranem nie wydłużają strony, a po przewinięciu mają swoje zdjęcia
  const tall = () => at(() => document.querySelector('#aiPage main').scrollHeight), guess = await tall();
  await page.addStyleTag({ content: '#aiPage.ocena .row{content-visibility:visible}' }); const real = await tall(); assert.ok(Math.abs(guess / real - 1) < .2, `${guess} zamiast ${real}`);
  await at(() => { [...document.querySelectorAll('style')].at(-1).remove(); document.querySelector('#aiPage main').scrollTop = 1e6; });
  await page.waitForFunction(() => /** @type {HTMLImageElement} */ ([...document.querySelectorAll('#aiPage main .see img')].at(-1)).naturalWidth);
  // widać wszystkie części albo wybrane, ale zawsze choć jedną
  const parts = () => page.locator('#aiPage .row').first().locator('h3').allTextContents().then(all => all.map(t => t.split(' ')[0]));
  assert.deepEqual(await parts(), ['Zdjęcie', 'Technika', 'Co']);
  await page.click('#aiPage [data-p="show:tech"]'); await page.click('#aiPage [data-p="show:fixes"]'); assert.deepEqual(await parts(), ['Zdjęcie']); await shot('ai-samo-zdjecie');
  await page.click('#aiPage [data-p="show:photo"]'); assert.deepEqual(await parts(), ['Zdjęcie']);
  await page.click('#aiPage [data-p="show:tech"]'); await page.click('#aiPage [data-p="show:fixes"]');
  await page.click('#aiPage [data-p="view:gaps"]'); const gaps = await order('gap'); assert.ok(gaps.length < favs && gaps.every(g => g >= 15)); assert.deepEqual(gaps, [...gaps].sort((a, b) => b - a));
  await page.click('#aiPage [data-p="view:gems"]'); assert.ok(await at(() => { const l = [...document.querySelectorAll('#aiPage .row')].map(r => AI.page.rows.find(x => x.nr === +r.dataset.nr)); return l.length && l.every(r => r.photo >= 70 && r.photo > r.program.razem); }));
  await page.locator('#aiPage .see').first().click(); await page.locator('#aiBig').waitFor(); await key('Escape'); assert.ok(await page.locator('#aiPage').isVisible());
  await page.click('#aiPage [data-p=export]'); await page.waitForFunction(() => document.getElementById('aiPage').textContent.includes('photoselector-poprawki'));
  await key('Escape'); assert.ok(await page.locator('#aiPage').isHidden()); assert.ok(!await at(() => lib.inert));

  // wybór na sociale: temat, liczba, kolejność i dalsza droga zdjęć
  await at(() => { B.sent = null; B.menu = 'stage'; renderLib(); });
  await page.click('[data-a^="aipick"]'); await page.fill('#aiWords', 'Spokojny poranek nad wodą');
  // jeden wpis mieści 20 zdjęć, a większy wybór to już album
  const counts = page.locator('#aiTask [data-count]'); assert.deepEqual(await counts.allTextContents(), ['1', '3', '5', '10', '20', '50', '100']);
  assert.ok(await counts.evaluateAll(a => a.every(b => b.scrollWidth <= b.clientWidth)));
  await page.click('#aiTask [data-count="20"]'); assert.ok(!(await text('#aiLeft')).includes('na album'));
  // własna liczba z klawiatury: bez liter, najwyżej 200, a puste pole nic nie zmienia
  const own = page.locator('#aiCount'), counted = () => at(() => [AI.task.count, [...document.querySelectorAll('#aiTask [data-count][aria-pressed=true]')].map(b => b.textContent).join(), $('aiCount').value]);
  await own.click(); await page.keyboard.type('1x50'); assert.deepEqual(await counted(), [150, '', '150']); assert.ok((await text('#aiLeft')).includes('na album'));
  await page.keyboard.press('Tab'); await shot('ai-album-zadanie');
  await own.fill('999'); assert.deepEqual(await counted(), [200, '', '200']);
  await own.fill(''); await page.keyboard.press('Tab'); assert.deepEqual(await counted(), [200, '', '200']);
  await own.fill('0'); await page.keyboard.press('Tab'); assert.deepEqual(await counted(), [200, '', '200']);
  await page.click('#aiTask [data-eye=street]'); assert.deepEqual(await counted(), [200, '', '200']); await page.click('#aiTask [data-eye=world]');
  await page.click('#aiTask [data-count="20"]'); assert.deepEqual(await counted(), [20, '20', '']);
  await page.click('#aiTask [data-count="3"]');
  assert.equal(await page.locator('#aiTask [data-eye=world]').getAttribute('aria-pressed'), 'true'); await shot('ai-sociale-zadanie');
  await page.click('#aiGo'); await page.locator('#aiDone').waitFor(); assert.ok((await text('#aiDone')).includes('/wybierz-zdjecia')); await page.click('#aiGo');
  const c = (await last('ai_prepare')).order; assert.deepEqual([c.kind, c.words, c.count, c.eye], ['wybor', 'Spokojny poranek nad wodą', 3, 'world']);
  const chosen = await at(() => { const j = AIF.jobs[0]; AIF.rows[j.id] = [2, 0, 3].map((k, i) => ({ nr: k + 1, id: j.ids[k], name: 'DSCF' + j.ids[k], reason: ['Na początek, bo samotna łódka we mgle od razu daje spokój tego poranka.', 'Po szerokim widoku przychodzi człowiek i skala.', 'Szczegół na koniec: krople na linie domykają opowieść.'][i] })); return loadAi().then(() => AIF.rows[j.id].map(r => r.id)); });
  assert.ok((await at(() => B.sent.text)).startsWith('Wybór na sociale'));
  await page.click('[data-a=showsent]'); await page.locator('#aiPage.wybor').waitFor(); assert.ok((await text('#aiPage')).includes('temat: „Spokojny poranek nad wodą”'));
  await page.waitForFunction(() => [...document.querySelectorAll('#aiPage .deal img')].every(i => i.naturalWidth)); await shot('ai-sociale');
  // przestawianie myszą i z klawiatury, a potem powrót do kolejności od AI
  const nrs = () => at(() => [AI.page.rows.map(r => r.nr), [...document.querySelectorAll('#aiPage .deal')].map(c => +c.dataset.p.slice(5)), [...document.querySelectorAll('#aiPage .pair i')].map(i => i.textContent)]), mid = async i => { const b = await page.locator('#aiPage .deal').nth(i).boundingBox(); return [b.x, b.y + b.height / 2, b.width]; };
  assert.ok(await page.locator('#aiPage [data-p=asai]').isHidden());
  const [fx, fy, fw] = await mid(2), [tx, ty] = await mid(0);
  await page.mouse.move(fx + fw / 2, fy); await page.mouse.down(); await page.mouse.move(tx + 60, ty, { steps: 6 }); await shot('ai-sociale-przeciaganie'); await page.mouse.up();
  assert.deepEqual(await nrs(), [[4, 3, 1], [4, 3, 1], ['1', '2', '3']]); assert.equal(await at(() => AI.page.off.size), 0);
  await at(() => refreshPage()); assert.deepEqual((await nrs())[1], [4, 3, 1]);
  await page.locator('#aiPage .deal').nth(0).focus(); await page.keyboard.press('Shift+ArrowRight'); assert.deepEqual((await nrs())[1], [3, 4, 1]); await page.keyboard.press('Shift+ArrowRight'); assert.deepEqual((await nrs())[1], [3, 1, 4]);
  assert.ok(await page.locator('#aiPage [data-p=asai]').isHidden()); await page.keyboard.press('Shift+ArrowLeft'); assert.deepEqual((await nrs())[1], [3, 4, 1]);
  await page.click('#aiPage [data-p=asai]'); assert.deepEqual(await nrs(), [[3, 1, 4], [3, 1, 4], ['1', '2', '3']]); assert.deepEqual(await at(() => JSON.parse(localStorage.getItem('aiOrder'))), []);
  await page.click('#aiPage [data-p="pick:1"]'); assert.ok((await text('#aiPage [data-p=copy]')).includes('2 zdjęcia')); assert.deepEqual((await nrs())[2], ['1', '', '2']);
  await page.click('#aiPage [data-p=copy]'); assert.ok(await page.locator('#take').isVisible()); assert.deepEqual(await at(() => [TAKE.list.map(p => p.id), [...TAKE.on]]), [[chosen[0], chosen[2]], [chosen[0], chosen[2]]]); assert.equal(await at(() => TAKE.count), true);
  await key('Escape'); const again = () => at(() => openJob(AIF.jobs[0].id));
  await again(); await page.click('#aiPage [data-p=select]'); assert.deepEqual(await at(() => [...B.picked]), chosen); await at(() => { B.picked.clear(); B.view = 'sessions'; renderLib(); });
  await again(); await page.click('#aiPage [data-p=collage]'); assert.deepEqual(await at(() => KO.prints.map(x => x.p.id)), chosen); await at(() => leaveCollage(true));
  await again(); await at(() => { AIF.rows[AI.page.job] = []; return refreshPage(); }); assert.ok((await text('#aiPage')).includes('nie znalazło')); await key('Escape');
  await at(() => { AIF.jobs.shift(); return loadAi(); });

  // przerabianie
  await at(() => { B.sent = null; B.menu = 'stage'; renderLib(); });
  await page.click('[data-a^="airework"]'); await page.fill('#aiWords', 'Jednolite retro, jak ze starego filmu.');
  assert.equal(await at(() => AI.task.scope), 'keep');
  await tellsAll(page, '#aiTask', ['rework', 'model', 'effort']); await shot('ai-zadanie');
  await page.click('#aiTask [data-todo=style]'); await page.click('#aiTask [data-todo=light]'); assert.ok(await page.locator('#aiGo').isDisabled());
  await page.click('#aiTask [data-todo=style]'); await page.click('#aiTask [data-todo=crop]'); await page.click('#aiGo'); await page.locator('#aiDone').waitFor();
  const w = (await last('ai_prepare')).order;
  assert.deepEqual([w.kind, w.tasks, w.words], ['przerobka', { style: true, light: false, crop: true }, 'Jednolite retro, jak ze starego filmu.']);
  await page.click('#aiGo');
  // podglądy powstają tylko dla wierszy, które widać, a nie dla wszystkich 20 zdjęć (40 obrazów)
  const viewed = (await calls('ai_view')).length, visible = () => at(() => { const end = $('aiPage').querySelector('main').getBoundingClientRect().bottom + 300; return [...document.querySelectorAll('#aiPage [data-view]')].filter(i => i.getBoundingClientRect().top < end).length; });
  await at(() => { const j = AIF.jobs[0]; AIF.rows[j.id] = j.ids.slice(0, 20).map((id, i) => ({ nr: i + 1, id, name: 'DSCF' + id, crop: i === 2, plain: false, reason: ['Pasuje do reszty serii.', 'Brzeg ginął w czerni.'][i % 2], edit: { light: { exposure: i % 3 ? 0 : .4, highlights: i % 4 ? 0 : -.3, shadows: 0 }, color: { style: 'retro', power: 1, warm: 0, contrast: i % 5 ? 0 : .08, saturation: 0 } } })); return loadAi().then(() => openJob(j.id)); });
  const seen = await visible(); assert.ok(seen >= 8 && seen < 40, String(seen));
  await page.waitForFunction(n => document.querySelectorAll('#aiPage img[src^=blob]').length >= n, seen); await page.waitForTimeout(200);
  assert.equal((await calls('ai_view')).length - viewed, seen);
  assert.ok((await text('#aiPage h1')).includes('jednolite retro'));
  await page.locator('#aiPage .deal').nth(1).click(); assert.ok((await text('#aiPage [data-p=save]')).includes('19'));
  await shot('ai-propozycje');
  await page.click('#aiPage [data-p=none]'); assert.ok(await page.locator('#aiPage [data-p=save]').isDisabled());
  await page.click('#aiPage [data-p=all]'); await page.locator('#aiPage .deal').nth(0).click();
  await page.click('#aiPage [data-p=save]'); await page.locator('#aiPage').waitFor({ state: 'hidden' });
  assert.deepEqual((await last('ai_save')).nrs, Array.from({ length: 19 }, (_, i) => i + 2));
  assert.equal(await at(() => B.sent.text), 'Zapisano 19 zdjęć w „Ania i Marek AI”');
  await page.click('[data-a=showsent]'); await shot('ai-zapisane');

  // dziennik uwag
  await at(() => { AIF.notes = [['ostrosc', 'Mgła wygląda jak nieostrość', 'Mierzyć ostrość na najbliższym planie', 'Czubki drzew są ostre, miękki jest tylko daleki las.', true], ['ostrosc', 'Mgła wygląda jak nieostrość', 'Gładki piasek to nie rozmycie', 'Zdjęcie ma mało krawędzi.', null], ['ekspozycja', 'Noc oceniana jak niedoświetlenie', 'Ciemne niebo jest zamierzone', 'Najjaśniejsze miejsca są w normie.', false]].map(([part, topic, text, reason, good], i) => ({ id: 'u' + i, photo: 'DSCF100' + i, job: '', part, topic, text, reason, good, shot: i + 1, program: { razem: 60 + i, ostrosc: 48, ekspozycja: 41 } })); return loadAi().then(() => options(true)); });
  await page.click('#devNotes'); await page.locator('#aiPage.uwagi').waitFor();
  assert.equal(await page.locator('#aiPage section').count(), 2);
  await page.locator('#aiPage [data-good="1"]').nth(1).click(); assert.deepEqual(await last('ai_note'), { id: 'u1', good: true });
  await shot('ai-uwagi');
  await page.click('#aiPage [data-p=good]'); assert.equal(await page.locator('#aiPage .row').count(), 2);
  await page.click('#aiPage [data-p="part:ekspozycja"]'); assert.equal(await page.locator('#aiPage .row').count(), 0);
  await key('Escape');

  // lista zadań, usuwanie, błąd folderu i mały ekran
  await at(() => options(true)); assert.equal(await page.locator('#devJobs .job').count(), 2);
  await page.locator('#devJobs [data-forget]').first().click(); await page.click('#askYes'); await page.waitForFunction(() => document.querySelectorAll('#devJobs .job').length === 1);
  await page.setViewportSize({ width: 960, height: 640 }); await page.locator('#devOff').scrollIntoViewIfNeeded(); await shot('ai-ustawienia-male');
  await at(() => { options(false); B.sent = null; return openTask(B.sessions[0], 'ocena'); }); await shot('ai-ocena-male');
  assert.ok(await at(() => { const r = document.getElementById('aiGo').getBoundingClientRect(); return r.bottom <= innerHeight && r.right <= innerWidth; }));
  await key('Escape');
  await at(() => openJob(AIF.jobs[0].id)); await shot('ai-oceny-male'); await key('Escape');
  await at(() => { window.aiBroken = 'Nie ma dostępu do folderu.'; return loadAi().then(() => options(true)); }); assert.ok((await text('#devSaid')).includes('Nie ma dostępu'));
  await at(() => { window.aiBroken = null; }); await page.click('#devUse'); assert.ok(await page.locator('#devParts').isHidden());
  await page.click('#devOff'); assert.ok(await page.locator('#dev').isHidden()); assert.equal(await at(() => aiMenu(B.sessions[0])), '');
  await t.end();
}

(async () => {
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  const all = { browse, photos, drops, states, moved, small, camera, nikon, phone, versions, collage, ai, settings, many }, wanted = process.argv.slice(2);
  try {
    const bad = await runParts(Object.entries(all).filter(([n]) => !wanted.length || wanted.includes(n)).map(([n, f]) => [n, () => f(browser)]));
    for (const b of bad) console.error(b.stack.split('\n').filter(l => !/^\s+[[-]|waiting|retrying/.test(l)).slice(0, 14).join('\n') + '\n');
    if (bad.length) process.exitCode = 1; else console.log('OK: biblioteka (atrapa)');
  } finally { await browser.close(); }
})().catch(err => { console.error(err); process.exitCode = 1; });
