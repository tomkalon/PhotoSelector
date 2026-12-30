// Paczka MSIX do Sklepu Microsoft. Najpierw trzeba zbudować program:
//   cargo build --release -p photoselector
//   target\tools\node\node.exe store\pack.cjs [inny plik programu]
// Gotowy plik trafia do target\store. Podpisuje go Sklep, więc sam nie da się zainstalować dwuklikiem.
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const root = path.join(__dirname, '..'), exe = path.resolve(process.argv[2] ?? path.join(root, 'target/release/photoselector.exe')), out = path.join(root, 'target/store'), files = path.join(out, 'files');
const stop = text => { console.error(text); process.exit(1); };

// wartości z Partner Center: Product management, Product identity
const id = JSON.parse(fs.readFileSync(path.join(__dirname, 'identity.json'), 'utf8'));
if (!id.name) Object.assign(id, { name: 'PhotoSelector.Proba', publisher: 'CN=Proba', publisherName: 'Proba' });
if (!/^[A-Za-z0-9.-]{3,50}$/.test(id.name) || !/photoselector/i.test(id.name)) stop('Po nazwie paczki program poznaje, że jest ze Sklepu, więc musi w niej być „PhotoSelector” (app/src/shop.rs).');

const version = /^version = "(\d+)\.(\d+)\.(\d+)"/m.exec(fs.readFileSync(path.join(root, 'app/Cargo.toml'), 'utf8'))?.slice(1).map(Number);
if (!version) stop('Nie znaleziono wersji w app/Cargo.toml.');
// Sklep nie przyjmuje numeru zaczynającego się od zera, więc pierwszą wersją w Sklepie będzie 1.0.0. Czwarta liczba należy do Sklepu
const number = `${version.join('.')}.0`;
const trial = version[0] < 1 || id.name === 'PhotoSelector.Proba';

if (!fs.existsSync(exe)) stop('Najpierw zbuduj program: cargo build --release -p photoselector');
if (!fs.readFileSync(exe).includes(`${version.join('.')}`)) stop(`Program w target\\release nie jest w wersji ${version.join('.')}. Zbuduj go jeszcze raz.`);

const kits = 'C:/Program Files (x86)/Windows Kits/10/bin';
const kit = fs.existsSync(kits) && fs.readdirSync(kits).filter(v => fs.existsSync(`${kits}/${v}/x64/makeappx.exe`)).sort((a, b) => a.localeCompare(b, 'en', { numeric: true })).at(-1);
if (!kit) stop('Brakuje Windows SDK z programem makeappx.');
const run = (tool, ...args) => {
  try { execFileSync(`${kits}/${kit}/x64/${tool}.exe`, args, { cwd: files, stdio: 'pipe' }); } catch (e) { stop(`${tool}: ${e.stdout}${e.stderr}`); }
};

fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(files, { recursive: true });
fs.copyFileSync(exe, path.join(files, 'photoselector.exe'));
fs.cpSync(path.join(__dirname, 'images'), path.join(files, 'images'), { recursive: true });
for (const f of ['LICENSE', 'LICENSE-LIBRARIES.txt', 'LICENSE-THIRD-PARTY.txt']) fs.copyFileSync(path.join(root, f), path.join(files, f));
const esc = s => s.replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`);
const manifest = fs.readFileSync(path.join(__dirname, 'AppxManifest.xml'), 'utf8').replace(/<!-- Szablon.*?-->\r?\n/, '').replace(/\{\{(\w+)\}\}/g, (_, k) => esc({ ...id, version: number }[k] ?? stop('Brak pola ' + k)));
fs.writeFileSync(path.join(files, 'AppxManifest.xml'), manifest);

// spis obrazków: dzięki niemu Windows wybiera właściwy rozmiar ikony
const config = path.join(out, 'pri.xml');
run('makepri', 'createconfig', '/cf', config, '/dq', 'pl-PL', '/pv', '10.0.0', '/o');
// bez dzielenia na osobne pliki: jest jedna paczka z wszystkimi rozmiarami
fs.writeFileSync(config, fs.readFileSync(config, 'utf8').replace(/<packaging>[\s\S]*?<\/packaging>/, ''));
run('makepri', 'new', '/pr', files, '/cf', config, '/mn', path.join(files, 'AppxManifest.xml'), '/of', path.join(files, 'resources.pri'), '/o');

const msix = path.join(out, `Gemma-PhotoSelector-${number}${trial ? '-proba' : ''}.msix`);
run('makeappx', 'pack', '/d', files, '/p', msix, '/o');
console.log(`${path.relative(root, msix)}, ${(fs.statSync(msix).size / 1e6).toFixed(1)} MB`);
if (trial) console.log('To paczka próbna. Do Sklepu potrzebna jest wersja co najmniej 1.0.0 i wartości z Partner Center w store/identity.json.');
