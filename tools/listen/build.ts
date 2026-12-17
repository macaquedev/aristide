// bun tools/listen/build.ts DIR [--serve]
// Static neighbour of an offline --audition export. No desktop build required.
import { readFileSync, existsSync } from 'node:fs';
import { resolve, relative, join, dirname } from 'node:path';

const root = resolve(process.argv[2] || 'reference');
const curated = existsSync(join(root, 'OrganLibrary/Compare.m3u8'));
const tracks = new Map<string, number>();
const clips: { url: string, name: string, organ: string, manual: string, seconds: number, peaks: number[] }[] = [];
const text = (name: string) => readFileSync(join(root,name), 'utf8').trim().split(/\r?\n/);

function add(path: string) {
  const previous = tracks.get(path);
  if (previous !== undefined) return previous;
  if (!path.endsWith('.wav') || relative(root, resolve(root, path)).startsWith('..')) throw Error(path);
  const data = readFileSync(join(root,path));
  // Aristide writes fixed-header stereo PCM24. The tour is PCM16.
  const width = data.readUInt16LE(34) / 8;
  if (![2,3].includes(width) || data.readUInt16LE(22) !== 2 ||
      data.toString('ascii',36,40) !== 'data') throw Error('Expected an Aristide WAV in ' + path);
  const frames = data.readUInt32LE(40) / (width * 2);
  const peaks = new Array(144).fill(0);
  for (let i = 0; i < frames; i += 8) {
    const k = Math.floor(i * peaks.length / frames);
    const pos = 44 + i * width * 2;
    peaks[k] = Math.max(peaks[k], Math.abs(data.readIntLE(pos,width)), Math.abs(data.readIntLE(pos+width,width)));
  }
  const max = Math.max(1,...peaks);
  const [number, source, manual, ...rest] = path.split('/').pop()!.slice(0,-4).split(' - ');
  const organ = curated ? (source?.startsWith('Solignac') ? 'Solignac' : 'GrandOrgue demo') : source;
  const name = rest.join(' - ').replace(/^\d{4}[_ ]/, '').replaceAll("'",'′');
  const id = clips.length;
  clips.push({
    url: path.split('/').map(encodeURIComponent).join('/'), organ, manual,
    name: path === 'Tour.wav' ? 'Organ tour' : name || number,
    seconds: frames / data.readUInt32LE(24),
    peaks: peaks.map(p => Math.round(100 * Math.sqrt(p/max)))
  });
  tracks.set(path,id);
  return id;
}
const list = (name:string) => text(name).map(line => add(join(dirname(name),line)));
const library = list(curated ? 'OrganLibrary/Listen.m3u8' : 'Listen.m3u8');
type Row = { title:string, ids:number[], labels:string[] };
const compare: Row[] = [], studies: Row[] = [];
const chapters: {time:number,label:string}[] = [];
if (curated) {
  compare.push({title:'Organ tour',ids:[add('Tour.wav')],labels:['Both organs']});
  const pair = list('OrganLibrary/Compare.m3u8');
  const chorus = list('PleinJeu/Listen.m3u8').filter(id=>clips[id].name==='Ensemble');
  pair.splice(-2,0,...chorus);
  const names = ['Bourdon 8′','Prestant 4′','Flute 4′','Plein jeu','Cornet','Solo reeds','Principal chorus','Full manual'];
  if (pair.length !== 2*names.length) throw Error('Unexpected comparison playlist');
  names.forEach((title,i)=>compare.push({title,ids:pair.slice(i*2,i*2+2),labels:['GrandOrgue demo','Solignac']}));
  for (const line of text('Tour.txt')) {
    const [time, organ, , stop] = line.split(/s  | - /);
    chapters.push({time:parseFloat(time),label:(organ.startsWith('Solignac')?'Solignac':'GrandOrgue demo')+' · '+stop.replace(/^\d{4}[_ ]/,'').replaceAll("'",'′')});
  }
  const variants = list('Studies.m3u8');
  ['Action','Wind','Room','Pitch filter'].forEach((title,i)=>{
    studies.push({title,ids:variants.slice(i*2,i*2+2),labels:['Original',title]});
  });
}
const music: Row[] = [];
const bach = ['Solignac-Foundations','Solignac-PleinJeu','0-Still'].map(n=>'Lab/music/'+n+'.wav');
if (curated && bach.slice(0,2).every(path=>existsSync(join(root,path)))) {
  const [light,full] = bach.slice(0,2).map(add);
  music.push({title:'Solignac',ids:[light,full],labels:['8′ + 4′','Plein jeu']});
  if (existsSync(join(root,bach[2]))) {
    music.push({title:'Two organs',ids:[add(bach[2]),full],labels:['GrandOrgue demo','Solignac']});
  }
}
const model = JSON.stringify({clips,library,compare,studies,chapters,music}).replaceAll('<','\\u003c');
const hasLab = existsSync(join(root,'Lab/public.json'));
const html = readFileSync(join(import.meta.dir,'player.html'),'utf8').replace('/*LIBRARY*/',()=>model)
  .replace('<!--LAB-->',hasLab?'<a href="Lab/index.html" style="margin-left:auto">Blind tests</a>':'');
const output = join(root,'index.html');
if (existsSync(output) && !readFileSync(output,'utf8').startsWith('<!doctype html><!-- Aristide listening room -->')) {
  throw Error('Refusing to replace an unrelated index.html');
}
await Bun.write(output,html);
console.log(output);
if (process.argv.includes('--serve')) {
  const paths = new Map([...tracks.keys()].map(p=>['/'+p,join(root,p)]));
  if (hasLab) {
    for (const path of JSON.parse(readFileSync(join(root,'Lab/public.json'),'utf8'))) {
      if (!/^(index\.html|scores\.zip|[a-z-]+\.csv|[a-z]+\/[^/\\]+\.wav)$/.test(path)) throw Error(path);
      paths.set('/Lab/'+path,join(root,'Lab',path));
    }
  }
  const server = Bun.serve({
    hostname:'127.0.0.1',port: Number(process.env.PORT || 8743),
    fetch(request) {
      const path = decodeURIComponent(new URL(request.url).pathname);
      if (path==='/' || path==='/index.html') return new Response(html,{headers:{'Content-Type':'text/html; charset=utf-8'}});
      const file=paths.get(path);
      if (!file) return new Response('Not found',{status:404});
      const wav=Bun.file(file);
      if (!path.endsWith('.wav')) return new Response(wav);
      const range=request.headers.get('range')?.match(/^bytes=(\d+)-(\d*)$/);
      const headers = {'Accept-Ranges':'bytes','Content-Type':'audio/wav'};
      if (!range) return new Response(wav,{headers});
      const start=Number(range[1]), end=Math.min(wav.size-1,Number(range[2]||wav.size-1));
      if(start>end) return new Response(null,{status:416});
      return new Response(wav.slice(start,end+1),{status:206,headers:{...headers,'Content-Range':`bytes ${start}-${end}/${wav.size}`}});
    }
  });
  console.log(server.url.href);
}
