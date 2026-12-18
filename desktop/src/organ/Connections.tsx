import { Cable } from 'lucide-react';
import { useState } from 'react';
import { Button, Drawer, Stack, Table, Text } from '@mantine/core';
import type { Snapshot } from '../api';
import { keyboards } from '../settings/ConsoleSettings';

type Row = NonNullable<Snapshot['midi']['connections']>[number];
const selection = (ids: number[]) => ids.join(',') || 'none';

export function Connections({ state, send, offerUndo }: {
  state: Snapshot;
  send: (path: string, values: Record<string, string | number>) => Promise<Snapshot>;
  offerUndo: (action?: () => void) => void;
}) {
  const [opened, setOpened] = useState(false);
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);
  const columns = keyboards(state.midi.keyboard_count ?? 3);
  const source = (id: number) => {
    const input = state.midi.keyboards?.[id];
    if (!input) return 'Unassigned';
    return input.channel ? `${input.device} · ch ${input.channel}` : input.device;
  };
  const change = async (division: string, keys: string, previous?: string) => {
    setPending(true);
    setFailed(false);
    try {
      await send('midi/connections', { division, keys });
      offerUndo(previous ? () => void change(division, previous) : undefined);
    } catch {
      setOpened(true);
      setFailed(true);
    } finally { setPending(false); }
  };
  const toggle = (row: Row, id: number) => selection(row.keyboards.includes(id)
    ? row.keyboards.filter(key => key !== id) : [...row.keyboards, id]);

  return <>
    <Button className="connections-trigger" aria-label="Connections" title="Connections" variant="default" onClick={() => setOpened(true)}>
      <Cable size={18} aria-hidden/><span>Connections</span>
    </Button>
    <Drawer opened={opened} onClose={() => setOpened(false)} title="Connections" position="right" size="min(850px, 100vw)"
      closeButtonProps={{ 'aria-label': 'Close connections' }}>
      <Stack>
        <Text c="dimmed">Changes apply to the next key press.</Text>
        <Table.ScrollContainer minWidth={220 + columns.length * 112}>
          <Table verticalSpacing="sm" horizontalSpacing="xs">
            <Table.Thead><Table.Tr>
              <Table.Th w={135}>Division</Table.Th>
              {columns.map(({ idx, name }) => <Table.Th ta="center" key={idx}>{name}
                <Text size="xs" c="dimmed">{source(idx)}</Text>
              </Table.Th>)}
              <Table.Th w={90}/>
            </Table.Tr></Table.Thead>
            <Table.Tbody>{state.manuals.map(({ idx, name }) => {
              const row = state.midi.connections?.find(r => r.manual === idx);
              if (!row) return null;
              const previous = row.custom ? selection(row.keyboards) : 'default';
              return <Table.Tr key={idx}>
                <Table.Th>{name}
                  {row.direct && <Text size="xs" c="dimmed">Direct input · select a keyboard to replace</Text>}
                </Table.Th>
                {columns.map(key => {
                  const on = row.keyboards.includes(key.idx);
                  return <Table.Td key={key.idx}>
                    <Button fullWidth size="md" aria-pressed={on} aria-label={`${key.name} plays ${name}`}
                      variant={on ? 'filled' : 'default'} disabled={pending}
                      onClick={() => void change(name, toggle(row, key.idx), previous)}>{on ? 'On' : 'Off'}</Button>
                  </Table.Td>;
                })}
                <Table.Td>{row.custom && <Button variant="subtle" aria-label={`Reset ${name}`} disabled={pending}
                  onClick={() => void change(name, 'default', previous)}>Reset</Button>}</Table.Td>
              </Table.Tr>;
            })}</Table.Tbody>
          </Table>
        </Table.ScrollContainer>
        {failed && <Text role="alert">Couldn’t save connections. Check that the instrument file is writable.</Text>}
      </Stack>
    </Drawer>
  </>;
}
