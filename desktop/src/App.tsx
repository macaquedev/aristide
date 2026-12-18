import { useCallback, useEffect, useRef, useState } from 'react';
import { ActionIcon, Button, Group, Loader, Modal, Stack, Text, Tooltip } from '@mantine/core';
import { ChevronLeft, ChevronRight, Settings, Undo2 } from 'lucide-react';
import { native, type Snapshot, type Stop } from './api';
import { formatFootage } from './footage';
import { useEngine } from './engine';
import { TuningPanel } from './tuning/TuningPanel';
import { SoundPanel } from './sound/SoundPanel';
import { OrganPanel } from './organ/OrganPanel';
import { LibraryPanel } from './library/LibraryPanel';
import { SettingsPanel } from './settings/SettingsPanel';

const panels = ['Play', 'Organ', 'Sound', 'Tuning', 'Library'] as const;
type Panel = typeof panels[number] | 'Settings';
type Command = ReturnType<typeof useEngine>['command'];

export function App() {
  const engine = useEngine();
  const { snapshot: state, command } = engine;
  const [panel, setPanel] = useState<Panel>('Play');
  const [selected, setSelected] = useState<number>();
  const [tuningScope, setTuningScope] = useState<string>();
  const [density, setDensity] = useState(() => localStorage.getItem('aristide-density') ?? 'comfortable');
  const [dismissedLoadError, setDismissedLoadError] = useState<string>();
  const [undo, setUndo] = useState<() => void>();
  const offerUndo = useCallback((action?: () => void) => setUndo(() => action), []);
  // Only an organ picked or created in the Library changes panel; rebuilds and saved copies stay where they are.
  const landing = useRef<Panel>(undefined);
  const loading = useRef(false);
  // Nothing loads at startup: with no organ, the app opens on the Library.
  const started = useRef(false);
  useEffect(() => {
    if (!state || started.current) return;
    started.current = true;
    if (!state.organ && !state.loading) setPanel('Library');
  }, [state]);
  useEffect(() => {
    if (state?.loading) loading.current = true;
    else if (loading.current) {
      loading.current = false;
      if (landing.current && !state?.load_error) setPanel(landing.current);
      landing.current = undefined;
    }
  }, [state?.loading, state?.load_error]);
  const error = engine.error ?? (state?.load_error !== dismissedLoadError ? state?.load_error : undefined);
  const errorTitle = engine.error === 'connection-lost' ? 'Aristide is not connected'
    : engine.error === 'change-failed' ? 'The change could not be made'
    : engine.error ? 'Audio is unavailable' : 'The organ could not be opened';
  const errorMessage = engine.error === 'connection-lost'
    ? native ? 'The connection to the sound engine was lost. Aristide will reconnect automatically when it is available.'
      : 'This browser view cannot reach the sound engine. Open the Aristide desktop app to play, or explore the design previews here.'
    : engine.error === 'change-failed' ? 'The sound engine could not complete that action. Check the current setting and try again.'
    : engine.error ? 'Check that your audio device is connected, then reopen Aristide.'
    : 'Check that the organ and its samples are still in their original folder, then choose it again.';
  return <div className="app" data-density={density}>
    <header className="topbar">
      <Text className="instrument" fw={600} title={state?.organ}>{state?.organ ?? 'Aristide'}</Text>
      <nav aria-label="Panels">{panels.map(name => <Button key={name} variant="subtle" color="gray"
        onClick={() => setPanel(name)} aria-current={panel === name ? 'page' : undefined}>{name}</Button>)}</nav>
      <Tooltip label={undo ? 'Undo' : 'Nothing to undo'}><ActionIcon variant="default" size="lg" disabled={!undo} aria-label="Undo" onClick={() => undo?.()}><Undo2 size={18}/></ActionIcon></Tooltip>
      {state?.memory && <Text className="meters" size="xs">{state.memory.resident_mb} MB</Text>}
      <Button className="panic" color="red" variant="outline" disabled={!engine.ready} onClick={() => command('panic')}>Panic</Button>
      <ActionIcon size="lg" variant={panel === 'Settings' ? 'filled' : 'default'} aria-label="Settings" onClick={() => setPanel('Settings')}><Settings size={20}/></ActionIcon>
    </header>
    <main>
      {!state && <Stack align="center" p="xl"><Group><Loader size="sm"/><Text>Connecting to the sound engine…</Text></Group>
        {!native && <><Text c="dimmed">Prototypes · no audio</Text><PreviewLinks/></>}
      </Stack>}
      {panel === 'Play' && state && <Play state={state} command={command} openLibrary={() => setPanel('Library')} openStop={stop => { setSelected(stop.id); setPanel('Organ'); }}/>} 
      {panel === 'Library' && <LibraryPanel state={state} send={engine.send} play={() => setPanel('Play')}
        load={path => { landing.current = 'Play'; command('organ/load', { path }); }}
        create={name => { landing.current = 'Organ'; return engine.send('organ/new', { name }).catch(error => { landing.current = undefined; throw error; }); }}/>}
      {panel === 'Settings' && <SettingsPanel state={state} send={engine.send} back={() => setPanel('Play')}
        density={density} changeDensity={value => { setDensity(value); localStorage.setItem('aristide-density', value); }}/>}
      {panel === 'Tuning' && (state?.organ ? <TuningPanel key={tuningScope} organ={state.organ} offerUndo={offerUndo} scope={tuningScope}/> : <Stack align="center" p="xl"><Text>Choose an organ to tune.</Text><Button onClick={() => setPanel('Library')}>Open Library</Button></Stack>)}
      {panel === 'Sound' && (state?.organ ? <SoundPanel organ={state.organ} offerUndo={offerUndo} openSettings={() => setPanel('Settings')}/> : <Stack align="center" p="xl"><Text>Choose an organ first.</Text><Button onClick={() => setPanel('Library')}>Open Library</Button></Stack>)}
      {panel === 'Organ' && (state?.organ ? <OrganPanel send={engine.send} organ={state.organ} state={state} stopId={state.stops.some(s => s.id === selected) ? selected : undefined}
        select={setSelected} offerUndo={offerUndo} openScope={(scope: string) => { setTuningScope(scope); setPanel('Tuning'); }}/>
        : <Stack align="center" p="xl"><Text>Choose an organ to edit.</Text><Button onClick={() => setPanel('Library')}>Open Library</Button></Stack>)}
    </main>
    <Modal opened={Boolean(error)} title={errorTitle} onClose={() => { engine.dismissError(); setDismissedLoadError(state?.load_error); }}>
      <Stack><Text>{errorMessage}</Text>
        {!native && engine.error === 'connection-lost' && <PreviewLinks/>}
        <Button onClick={() => { engine.dismissError(); setDismissedLoadError(state?.load_error); }}>Close</Button></Stack>
    </Modal>
  </div>;
}

function PreviewLinks() {
  return <Group><Button component="a" href="/?study=1&panel=build" variant="default">Preview stop editor</Button>
    <Button component="a" href="/?study=1&panel=tuning" variant="default">Preview Tuning</Button></Group>;
}

function Play({ state, command, openStop, openLibrary }: { state: Snapshot; command: Command; openStop: (stop: Stop) => void; openLibrary: () => void }) {
  if (!state.organ) return <Stack align="center" p="xl"><Text>Choose an organ to begin.</Text><Button onClick={openLibrary}>Open Library</Button></Stack>;
  return <div className="play">
    <div className="divisions">{state.manuals.map(manual => {
      const stops = state.stops.filter(stop => stop.midx === manual.idx);
      const drawn = stops.filter(stop => stop.on).length;
      const couplers = state.couplers.filter(c => !c.hidden && c.routes.some(r => r.from === manual.idx));
      return <section className="division" key={manual.idx} aria-label={manual.name}>
      <header className="division-heading"><div><strong>{manual.name}</strong>{state.manual_tuning?.filter(t => t.idx === manual.idx).map(t => <Text key={t.idx} size="xs" c="violet">{t.temperament}, {t.reference.hz}</Text>)}</div>
        <span title={`${drawn} of ${stops.length} stops drawn`}>{drawn} / {stops.length}</span>
      </header>
      <div className="stops">{stops.map(stop => <StopButton key={stop.id} stop={stop} open={() => openStop(stop)} toggle={() => command('stop', { id: stop.id, on: stop.on ? 0 : 1 })}/>)}</div>
      {couplers.length > 0 && <div className="couplers" role="group" aria-label="Couplers">{couplers.map(c => <Button className="coupler" key={c.idx} variant={c.on ? 'filled' : 'default'} aria-pressed={c.on} onClick={() => command('coupler', { idx: c.idx, on: c.on ? 0 : 1 })}>{c.name}</Button>)}</div>}
      <Group className="divisionals" gap="xs">{(state.combinations?.divisionals[String(manual.idx)] ?? []).map(n => <Button key={n} variant={state.combinations?.matching_divisionals[String(manual.idx)]?.includes(n) ? 'filled' : 'default'} aria-label={`${manual.name} piston ${n}`} onClick={() => command('divisional', { manual: manual.idx, n })}>{n}</Button>)}</Group>
    </section>;
    })}</div>
    <footer className="pistons"><Button variant={state.setter ? 'filled' : 'default'} aria-pressed={state.setter} onClick={() => command('setter', { on: state.setter ? 0 : 1 })}>Set</Button>
      <div className="generals" role="group" aria-label="Generals">{Array.from({ length: Math.max(8, ...state.generals) }, (_, i) => i + 1).map(n => <Button key={n} aria-label={`General ${n}`} variant={state.combinations?.matching_generals.includes(n) ? 'filled' : 'default'} onClick={() => command('general', { n })}>{n}</Button>)}</div>
      <Button variant="default" onClick={() => command('cancel')}>Cancel</Button>
      {state.combinations && state.combinations.frames > 0 && <div className="stepper">
      <Button variant="default" leftSection={<ChevronLeft size={20}/>} onClick={() => command('stepper', { go: 'prev' })}>Prev</Button>
      <span>{state.combinations.frame} / {state.combinations.frames}</span>
      <Button variant="default" rightSection={<ChevronRight size={20}/>} onClick={() => command('stepper', { go: 'next' })}>Next</Button></div>}
    </footer>
  </div>;
}

function StopButton({ stop, toggle, open }: { stop: Stop; toggle: () => void; open: () => void }) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const origin = useRef({ x: 0, y: 0 });
  const consumed = useRef(false);
  const clear = () => { clearTimeout(timer.current); };
  useEffect(() => clear, []);
  const footage = stop.pitch.footage ?? stop.pitch.native;
  const pitch = footage ? formatFootage(footage) : stop.ranks.length > 1 ? `${stop.ranks.length} ranks` : '';
  // Split a matching printed footage only. Preserve historic and retuned labels.
  const name = footage && stop.name.replace(/'$/, '′').endsWith(` ${pitch}`)
    ? stop.name.slice(0, -pitch.length).trimEnd() : stop.name;
  return <button className="stop" aria-pressed={stop.on} onContextMenu={e => { e.preventDefault(); open(); }}
    onPointerDown={e => { consumed.current = false; origin.current = { x: e.clientX, y: e.clientY }; if (e.button === 0) timer.current = setTimeout(() => { consumed.current = true; open(); }, 600); }}
    onPointerMove={e => { if (Math.hypot(e.clientX - origin.current.x, e.clientY - origin.current.y) > 10) { clear(); consumed.current = true; } }}
    onPointerUp={clear} onPointerCancel={() => { clear(); consumed.current = true; }} onPointerLeave={clear}
    onClick={() => { if (!consumed.current) toggle(); consumed.current = false; }}>
    <span className="stop-name">{name}{stop.custom && <span className="stop-mark" aria-label="custom"> ◇</span>}</span><span className="stop-pitch">{pitch}</span>
  </button>;
}
