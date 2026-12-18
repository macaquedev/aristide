import { useEffect, useRef, useState } from 'react';
import { Button, Drawer, Group, Loader, Select, Stack, Table, Text } from '@mantine/core';
import { COMPUTER_KEYBOARD, type Snapshot } from '../api';

type Send = (path: string, values?: Record<string, string | number>) => Promise<Snapshot>;
type Act = (path: string, values: Record<string, string | number>, message: string) => Promise<Snapshot | undefined>;
export function keyboards(count: number) {
  return [...Array.from({ length: count }, (_, i) => ({ idx: i + 1, name: `Keyboard ${i + 1}` })), { idx: 0, name: 'Pedal' }];
}
type Keyboard = ReturnType<typeof keyboards>[number];

const channels = [{ value: 'any', label: 'Any' }, ...Array.from({ length: 16 }, (_, i) => ({ value: String(i + 1), label: String(i + 1) }))];

export function ConsoleSettings({ state, send }: { state: Snapshot; send: Send }) {
  const [detecting, setDetecting] = useState(false);
  const [failure, setFailure] = useState<string>();
  const count = state.midi.keyboard_count;
  useEffect(() => () => { void send('midi/learn').catch(() => {}); }, [send]);
  if (!count) return <Text>Update the sound engine to configure keyboards.</Text>;
  const act: Act = (path, values, message) => {
    setFailure(undefined);
    return send(path, values).catch(() => { setFailure(message); return undefined; });
  };
  return <Stack>
    <Group justify="space-between">
      <Text fw={600}>Keyboards · all organs</Text>
      <Group>
        <Button variant="default" onClick={() => void act('midi/rescan', {}, 'MIDI devices could not be rescanned.')}>Rescan MIDI</Button>
        <Button onClick={() => setDetecting(true)}>Detect all</Button>
      </Group>
    </Group>
    <Table.ScrollContainer minWidth={600}><Table verticalSpacing="sm">
          <Table.Thead><Table.Tr><Table.Th>Keyboard</Table.Th><Table.Th>MIDI device</Table.Th><Table.Th>Channel</Table.Th><Table.Th/></Table.Tr></Table.Thead>
          <Table.Tbody>{keyboards(count).map(keyboard => <KeyboardRow key={keyboard.idx} keyboard={keyboard} state={state} act={act}/>)}</Table.Tbody>
        </Table></Table.ScrollContainer>
    <Group>
      <Select label="Hand keyboards" w={160} value={String(count)} allowDeselect={false}
        data={Array.from({ length: 128 }, (_, i) => ({ value: String(i + 1), label: String(i + 1),
          disabled: Object.keys(state.midi.keyboards ?? {}).some(id => Number(id) > i + 1) }))}
        onChange={v => v && void act('midi/keyboard_count', { count: v }, 'The keyboard count could not be changed.')}/>
      <Text c="dimmed">Choose what each keyboard plays in Organ → Connections.</Text>
    </Group>
    {failure && <Text c="red">{failure}</Text>}
    <DetectAll opened={detecting} state={state} send={send} close={() => setDetecting(false)}/>
  </Stack>;
}

function KeyboardRow({ keyboard, state, act }: { keyboard: Keyboard; state: Snapshot; act: Act }) {
  const input = state.midi.keyboards?.[keyboard.idx];
  const listening = state.midi.learning?.keyboard && state.midi.learning.manual === keyboard.idx;
  const ports = state.midi.ports.map(p => p.name);
  const devices = [{ value: 'none', label: 'None' }, ...[...new Set([COMPUTER_KEYBOARD, ...ports])].map(name => ({ value: name, label: name })),
    ...(input && !ports.includes(input.device) && input.device !== COMPUTER_KEYBOARD ? [{ value: input.device, label: `${input.device} (not connected)` }] : [])];
  const assign = (device: string, ch: string) => act('midi/assign', { keyboard: 1, manual: keyboard.idx, device, ...(ch === 'any' ? {} : { ch }) }, `${keyboard.name} could not be changed.`);
  const channel = input?.channel == null ? 'any' : String(input.channel);
  // A single MIDI cable can carry the whole stack. Reserve one free
  // channel per manual so selecting the next one keeps earlier rows.
  const chooseDevice = (device: string) => {
    if (device === 'none' || device === COMPUTER_KEYBOARD) {
      return assign(device === 'none' ? '' : device, 'any');
    }
    const busy = Object.values(state.midi.keyboards ?? {}).filter(k => k.device === device);
    const free = channels.slice(1).find(c => !busy.some(k => String(k.channel) === c.value));
    return assign(device, free?.value ?? channel);
  };
  return <Table.Tr data-learning={listening}>
    <Table.Td><Text fw={600}>{keyboard.name}</Text></Table.Td>
    {listening ? <Table.Td colSpan={2}><Group gap="sm" wrap="nowrap"><Loader size="xs"/>
        <Text>Press a key on {keyboard.name}.</Text></Group></Table.Td>
      : <>
        <Table.Td><Select aria-label={`${keyboard.name} MIDI device`} w={240} value={input?.device ?? 'none'} data={devices} allowDeselect={false}
          onChange={v => v && void chooseDevice(v)}/></Table.Td>
        <Table.Td><Select aria-label={`${keyboard.name} channel`} w={84} disabled={!input || input.device === COMPUTER_KEYBOARD} value={channel} data={channels} allowDeselect={false}
          onChange={v => v && input && void assign(input.device, v)}/></Table.Td>
      </>}
    <Table.Td>{listening
      ? <Button variant="default" onClick={() => void act('midi/learn', {}, 'Detection could not stop.')}>Cancel</Button>
      : <Button variant="default" onClick={() => void act('midi/learn', { keyboard: 1, manual: keyboard.idx, detect: 1 }, 'Detection could not start.')}>Detect</Button>}</Table.Td>
  </Table.Tr>;
}

/** Learn bottom to top, then the optional pedalboard. */
function DetectAll({ opened, state, send, close }: { opened: boolean; state: Snapshot; send: Send; close: () => void }) {
  const [step, setStep] = useState(0);
  const [missed, setMissed] = useState(false);
  const baseline = useRef<number>(undefined);
  // A poll answered before the learn request can show no wait yet; only a wait seen to end is a miss.
  const seen = useRef(false);
  const manuals = keyboards(state.midi.keyboard_count ?? 3);
  const keyboard = manuals[step];
  const assigned = manuals.filter(m => state.midi.keyboards?.[m.idx]).length;

  const listen = (index: number) => {
    setMissed(false);
    seen.current = false;
    if (index >= manuals.length) { baseline.current = undefined; void send('midi/learn').catch(() => {}); return; }
    baseline.current = state.midi.detected ?? 0;
    void send('midi/learn', { keyboard: 1, manual: manuals[index].idx, detect: 1 }).catch(() => setMissed(true));
  };
  const go = (index: number) => { setStep(index); listen(index); };

  useEffect(() => { if (opened) go(0); /* eslint-disable-next-line react-hooks/exhaustive-deps */ }, [opened]);
  useEffect(() => {
    if (!opened || baseline.current === undefined) return;
    if ((state.midi.detected ?? 0) > baseline.current) go(step + 1);
    else if (state.midi.learning) seen.current = true;
    else if (seen.current) { baseline.current = undefined; setMissed(true); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [state.midi, opened]);

  const finish = () => { baseline.current = undefined; void send('midi/learn').catch(() => {}); close(); };
  return <Drawer opened={opened} onClose={finish} position="right" title="Detect all" closeButtonProps={{ 'aria-label': 'Close' }}>
    <Stack>
      {manuals.map((manual, index) => {
        const input = state.midi.keyboards?.[manual.idx];
        return <Group key={manual.idx} justify="space-between" wrap="nowrap">
          <Text fw={index === step ? 600 : undefined}>{manual.name}</Text>
          {index < step && <Text size="sm" c={input ? undefined : 'dimmed'}>{input ? `✓ ${input.device}${input.channel ? ` · channel ${input.channel}` : ''}` : 'Unassigned'}</Text>}
        </Group>;
      })}
      {keyboard ? <>
        <Group gap="sm" wrap="nowrap"><Loader size="sm"/><Text fw={600}>{missed ? 'Nothing heard.' : `Press a key on ${keyboard.name}.`}</Text></Group>
        <Text size="sm" c="dimmed">Start at the bottom. Skip any keyboard you don’t have.</Text>
        <Group>{missed && <Button variant="default" onClick={() => listen(step)}>Try again</Button>}
          <Button variant="default" onClick={() => go(step + 1)}>Skip</Button></Group>
      </> : <Text fw={600}>{assigned} of {manuals.length} keyboards assigned.</Text>}
      <Group justify="flex-end"><Button onClick={finish}>{keyboard ? 'Stop' : 'Done'}</Button></Group>
    </Stack>
  </Drawer>;
}
