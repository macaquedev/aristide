import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { ActionIcon, Button, Group, Loader, Modal, Stack, Text, Tooltip } from '@mantine/core';
import { ChevronLeft, ChevronRight, Settings, Undo2 } from 'lucide-react';
import { native, type Snapshot, type Stop } from './api';
import { formatFootage } from './footage';
import { useEngine } from './engine';
import { TuningPanel } from './tuning/TuningPanel';
import { SoundPanel } from './sound/SoundPanel';
import { Connections } from './organ/Connections';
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
  const [settingsTab, setSettingsTab] = useState<string>();
  const [selected, setSelected] = useState<number>();
  const [tuningScope, setTuningScope] = useState<string>();
  const [division, setDivision] = useState<number>();
  const [density, setDensity] = useState(() => localStorage.getItem('aristide-density') ?? 'auto');
  const [dismissedLoadError, setDismissedLoadError] = useState<string>();
  const [undo, setUndo] = useState<() => void>();
  const offerUndo = useCallback((action?: () => void) => setUndo(() => action), []);
  // Only the Play sheet owns undo here. Editors manage their own history,
  // including when the engine gives the first editable copy a new name.
  useEffect(() => {
    if (panel === 'Play') return () => offerUndo(undefined);
  }, [panel, state?.organ, offerUndo]);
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
      if (landing.current && !state?.load_error) setDivision(undefined);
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
      <div className="instrument" title={state?.organ}>{state?.organ ?? 'Aristide'}</div>
      <nav aria-label="Panels">
        {panels.map(name => <button key={name} type="button" onClick={() => setPanel(name)}
          aria-current={panel === name ? 'page' : undefined}>{name}</button>)}
      </nav>
      {(panel === 'Play' || panel === 'Organ') && state?.organ && state.midi?.connections &&
        <Connections state={state} send={engine.send} offerUndo={offerUndo}/>}
      <Tooltip label={undo ? 'Undo' : 'Nothing to undo'}><ActionIcon variant="default" size="lg" disabled={!undo} aria-label="Undo" onClick={() => undo?.()}><Undo2 size={18}/></ActionIcon></Tooltip>
      {state?.memory && <Text className="meters" size="xs">{state.memory.resident_mb} MB</Text>}
      <Button className="panic" color="red" variant="outline" disabled={!engine.ready} onClick={() => command('panic')}>Panic</Button>
      <ActionIcon size="lg" variant={panel === 'Settings' ? 'filled' : 'default'} aria-label="Settings" onClick={() => { setSettingsTab(undefined); setPanel('Settings'); }}><Settings size={20}/></ActionIcon>
    </header>
    <main>
      {!state && <Stack align="center" p="xl"><Group><Loader size="sm"/><Text>Connecting to the sound engine…</Text></Group>
        {!native && <><Text c="dimmed">Prototypes · no audio</Text><PreviewLinks/></>}
      </Stack>}
      {panel === 'Play' && state && <Play division={division} jump={setDivision} state={state} command={command} openLibrary={() => setPanel('Library')} openStop={stop => { setDivision(stop.midx); setSelected(stop.id); setPanel('Organ'); }}/>}
      {panel === 'Library' && <LibraryPanel state={state} send={engine.send} play={() => setPanel('Play')}
        load={path => { landing.current = 'Play'; command('organ/load', { path }); }}
        create={name => { landing.current = 'Organ'; return engine.send('organ/new', { name }).catch(error => { landing.current = undefined; throw error; }); }}/>}
      {panel === 'Settings' && <SettingsPanel state={state} send={engine.send} initialTab={settingsTab}
        density={density} changeDensity={value => { setDensity(value); localStorage.setItem('aristide-density', value); }}/>}
      {panel === 'Tuning' && (state?.organ ? <TuningPanel key={tuningScope} organ={state.organ} offerUndo={offerUndo} scope={tuningScope}/> : <Stack align="center" p="xl"><Text>Choose an organ to tune.</Text><Button onClick={() => setPanel('Library')}>Open Library</Button></Stack>)}
      {panel === 'Sound' && (state?.organ ? <SoundPanel organ={state.organ} offerUndo={offerUndo} openSettings={() => { setSettingsTab('speakers'); setPanel('Settings'); }}/> : <Stack align="center" p="xl"><Text>Choose an organ first.</Text><Button onClick={() => setPanel('Library')}>Open Library</Button></Stack>)}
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

function Play({ state, command, openStop, openLibrary, division, jump }: {
  division?: number; jump: (id: number) => void; state: Snapshot; command: Command; openStop: (stop: Stop) => void; openLibrary: () => void }) {
  const desk = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useLayoutEffect(() => {
    if (!desk.current) return;
    const observer = new ResizeObserver(([entry]) => setWidth(entry.contentRect.width));
    observer.observe(desk.current);
    return () => observer.disconnect();
  }, [state.organ]);
  if (!state.organ) return <Stack align="center" p="xl"><Text>Choose an organ to begin.</Text><Button onClick={openLibrary}>Open Library</Button></Stack>;
  const groups = state.manuals.map(manual => {
    const stops = state.stops.filter(stop => stop.midx === manual.idx);
    return { manual, stops, drawn: stops.filter(stop => stop.on).length };
  });
  // Allow 222px per list and a 24px gutter. The wide index occupies one list.
  const capacity = Math.max(1, Math.floor((width + 24) / 246));
  const overflow = groups.length > capacity;
  const sidebar = overflow && capacity >= 3;
  const count = sidebar ? capacity - 1 : capacity;
  const selected = Math.max(0, groups.findIndex(group => group.manual.idx === division));
  // Balance the last group without shifting neighbouring stops when a
  // player picks another division in the same group.
  const pageSize = overflow ? Math.ceil(groups.length / Math.ceil(groups.length / count)) : count;
  const first = Math.floor(selected / pageSize) * pageSize;
  const show = (id: number) => {
    jump(id);
    requestAnimationFrame(() => {
      const column = desk.current?.querySelector<HTMLElement>('.division[data-selected]');
      column?.scrollTo(0, 0);
      column?.focus({ preventScroll: true });
    });
  };
  return <div className="play">
    <div className="registration" ref={desk}>
      {sidebar ? <nav className="division-index" aria-label="Divisions">
        {groups.map(({ manual, drawn }, i) => <button key={manual.idx}
          aria-current={i === selected ? 'location' : undefined}
          onClick={() => show(manual.idx)}>
          {manual.name} <span aria-label={`${drawn} drawn`}>{drawn}</span>
        </button>)}
      </nav> : overflow && <select className="division-picker" aria-label="Show division"
        value={groups[selected].manual.idx} onChange={event => show(Number(event.target.value))}>
        {groups.map(({ manual, drawn }) => <option key={manual.idx} value={manual.idx}>{manual.name} · {drawn} drawn</option>)}
      </select>}
      <div className="divisions">{groups.map(({ manual, stops, drawn }, i) => {
        const couplers = state.couplers.filter(c => !c.hidden && c.routes.some(r => r.from === manual.idx));
        const route = state.midi?.connections?.find(row => row.manual === manual.idx);
        const inputs = route?.keyboards.map(id => id ? `Keyboard ${id}` : 'Pedal').join(' + ');
        const tuning = state.manual_tuning?.find(t => t.idx === manual.idx);
        const pistons = state.combinations?.divisionals[String(manual.idx)] ?? [];
        return <section className="division" hidden={i < first || i >= first + pageSize} tabIndex={-1}
          data-selected={overflow && i === selected ? true : undefined} key={manual.idx} aria-label={manual.name}>
          <header className="division-heading">
            <div className="division-title">
              <strong>{manual.name}</strong>
              {route && <span className="source">{route.direct ? 'Direct input' : inputs || 'Unconnected'}</span>}
              {tuning && <Text size="xs" c="violet">{tuning.temperament}, {tuning.reference.hz}</Text>}
              <span className="tally">{drawn} / {stops.length} drawn</span>
            </div>
          </header>
          <div className="stops">
            {stops.map(stop => <StopButton key={stop.id} stop={stop} open={() => openStop(stop)}
              toggle={() => command('stop', { id: stop.id, on: stop.on ? 0 : 1 })}/>)}
          </div>
          <div className="auxiliary">
            {couplers.length > 0 && <div className="couplers" role="group" aria-label="Couplers">
              {couplers.map(c => <button className="coupler" key={c.idx} aria-pressed={c.on}
                onClick={() => command('coupler', { idx: c.idx, on: c.on ? 0 : 1 })}>{c.name}</button>)}
            </div>}
            {pistons.length > 0 && <div className="divisionals">
              {pistons.map(n => <button key={n} aria-pressed={state.combinations?.matching_divisionals[String(manual.idx)]?.includes(n) ?? false}
                aria-label={`${manual.name} piston ${n}`} onClick={() => command('divisional', { manual: manual.idx, n })}>{n}</button>)}
            </div>}
          </div>
        </section>;
      })}</div>
    </div>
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
  const label = [name, pitch, stop.custom && 'custom'].filter(Boolean).join(' ');
  return <button className="stop" aria-label={label} aria-pressed={stop.on} onContextMenu={e => { e.preventDefault(); open(); }}
    onPointerDown={e => { consumed.current = false; origin.current = { x: e.clientX, y: e.clientY }; if (e.button === 0) timer.current = setTimeout(() => { consumed.current = true; open(); }, 600); }}
    onPointerMove={e => { if (Math.hypot(e.clientX - origin.current.x, e.clientY - origin.current.y) > 10) { clear(); consumed.current = true; } }}
    onPointerUp={clear} onPointerCancel={() => { clear(); consumed.current = true; }} onPointerLeave={clear}
    onClick={() => { if (!consumed.current) toggle(); consumed.current = false; }}>
    <span className="stop-name">{name}{stop.custom && <span className="stop-mark" aria-label="custom"> ◇</span>}</span><span className="stop-pitch">{pitch}</span>
  </button>;
}
