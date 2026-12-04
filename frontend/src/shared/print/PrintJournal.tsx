// The lines of a جنرل entry on its slip (plan 112, PRD 16.4, FR-19.10): each account with its code, the
// amount on its side (بنام or جمع) and the line's note. A جنرل entry has no single party, so the slip
// draws this instead of the party block. Every amount is a string the backend wrote; the total and its
// words are under it as on any slip (CLAUDE.md rule 1). On the 80 mm roll a line is two rows of text.

import { useLocalization } from '@fluent/react';
import { Code } from '../ui/Code';
import { Num } from '../ui/Num';
import { PrintName } from './PrintName';
import type { Paper, PrintJournalLine } from './types';

/** The Fluent message of each column head. */
const HEAD_ID = {
  account: 'print-journal-col-account',
  debit: 'print-journal-col-debit',
  credit: 'print-journal-col-credit',
  note: 'print-journal-col-note',
} as const;

function Account({ line }: { line: PrintJournalLine }) {
  return (
    <>
      <Code>{line.code}</Code> <PrintName name={line.name} tag={line.tag} />
    </>
  );
}

/** The roll: the account on one row, then its side and amount, then the note. */
function CompactJournal({ lines }: { lines: readonly PrintJournalLine[] }) {
  const { l10n } = useLocalization();
  return (
    <ul className="print-compact">
      {lines.map((line, index) => (
        <li key={index} className="print-compact-line">
          <div className="print-compact-name">
            <Account line={line} />
          </div>
          <div className="print-compact-row">
            <span>{l10n.getString(line.debit === null ? HEAD_ID.credit : HEAD_ID.debit)}</span>
            <Num>{line.debit ?? line.credit}</Num>
          </div>
          {line.note === null ? null : (
            <div className="print-compact-sub">
              <bdi dir="auto">{line.note}</bdi>
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}

export function PrintJournal({
  lines,
  paper,
}: {
  lines: readonly PrintJournalLine[];
  paper: Paper;
}) {
  const { l10n } = useLocalization();
  if (paper === 'mm80') return <CompactJournal lines={lines} />;
  return (
    <table className="print-table">
      <thead>
        <tr>
          <th scope="col">{l10n.getString(HEAD_ID.account)}</th>
          <th scope="col" className="print-num print-col-num">
            {l10n.getString(HEAD_ID.debit)}
          </th>
          <th scope="col" className="print-num print-col-num">
            {l10n.getString(HEAD_ID.credit)}
          </th>
          <th scope="col">{l10n.getString(HEAD_ID.note)}</th>
        </tr>
      </thead>
      <tbody>
        {lines.map((line, index) => (
          // The same account can have two lines, so the position is the key.
          <tr key={index}>
            <td>
              <Account line={line} />
            </td>
            <td className="print-num print-col-num">
              <Num>{line.debit ?? ''}</Num>
            </td>
            <td className="print-num print-col-num">
              <Num>{line.credit ?? ''}</Num>
            </td>
            <td>
              <bdi dir="auto">{line.note ?? ''}</bdi>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
