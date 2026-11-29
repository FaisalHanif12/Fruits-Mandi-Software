// The printed روزنامچہ (PRD FR-19.18, FR-19.3, FR-19.13, plan 103): the shared header of every print,
// the day's cash, the check "debit = credit" and the entries by type, then one compact table for the
// whole day in the same block layout as the screen: each entry is a body of the table with its header
// line, its journal lines and its total, kept together on a page where it fits; the column heads repeat
// on every page; the day's total stands once under the last block. Every figure, date and name is
// already written by the backend in the print language; this file lays them out, writes the words in
// that language, and adds up nothing (CLAUDE.md rule 1). The preview and the hidden print window draw
// this same page.

import { useLocalization } from '@fluent/react';
import type { Ref } from 'react';
import { PrintHeader, PrintRoot, PrintScreenFooter, PrintText } from '../../../shared/print';
import { withoutIsolation } from '../../../shared/i18n';
import { scriptOf } from '../../../shared/text/scriptHint';
import { Code, Num, ScriptText, stampTimeText } from '../../../shared/ui';
import { entryMessageId, typeMessageId } from '../kinds';
import type { RoznamchaPrintData, RoznamchaPrintEntry } from '../types';

/** A note typed by hand, in the font of its own script whatever the print language, its digits kept as numbers. */
function Typed({ text }: { text: string }) {
  return (
    <bdi lang={scriptOf(text)}>
      <PrintText text={text} />
    </bdi>
  );
}

/** The word of the entry's state, when it is not simply in force. */
function stateWords(entry: RoznamchaPrintEntry): string[] {
  const ids: string[] = [];
  if (entry.status === 'reversed') ids.push('roznamcha-status-old');
  if (entry.status === 'reversal') ids.push('roznamcha-status-reversal');
  if (entry.is_cancelled) ids.push('roznamcha-status-cancelled');
  return ids;
}

/** The header line of one entry: what it is, when, who it is about, its lots, note and marks. */
function EntryHead({ entry, day }: { entry: RoznamchaPrintEntry; day: string }) {
  const { l10n } = useLocalization();
  const kind = l10n.getString(entryMessageId(entry.kind));
  const title =
    entry.number === null
      ? kind
      : l10n.getString('report-doc-number', { kind, number: entry.number });
  const abouts = [
    ...entry.parties,
    ...(entry.more_parties === null
      ? []
      : [l10n.getString('roznamcha-more-parties', { count: entry.more_parties })]),
    entry.partner,
    entry.expense_head,
    entry.garden,
    entry.trip,
  ].filter((text): text is string => text !== null);
  return (
    <span className="print-roznamcha-head-words">
      <span className="print-roznamcha-title">
        <PrintText text={withoutIsolation(title)} />
      </span>
      {/* An entry saved on another day than the one printed says that day too. */}
      {entry.saved_date === day ? null : <Num>{entry.saved_date}</Num>}
      <bdi>{stampTimeText(entry.saved_time, l10n)}</bdi>
      {abouts.length === 0 ? null : (
        <span>
          {abouts.map((about, index) => (
            <span key={index}>
              {index === 0 ? null : <span>{l10n.getString('roznamcha-name-comma')} </span>}
              <PrintText text={about} />
            </span>
          ))}
        </span>
      )}
      {entry.lots.map((lot, index) => (
        <span key={index} className="print-roznamcha-lot">
          <PrintText text={lot} />
        </span>
      ))}
      {entry.narration === null || entry.narration === '' ? null : (
        <span className="print-roznamcha-muted">
          <Typed text={entry.narration} />
        </span>
      )}
      {entry.edited === null ? null : (
        <span className="print-roznamcha-muted">
          {l10n.getString('edit-mark')} <Num>{entry.edited.date}</Num>
        </span>
      )}
      {stateWords(entry).map((id) => (
        <span key={id} className="print-roznamcha-state">
          {l10n.getString(id)}
        </span>
      ))}
    </span>
  );
}

function EntryBody({ entry, day }: { entry: RoznamchaPrintEntry; day: string }) {
  const { l10n } = useLocalization();
  return (
    <tbody className="print-roznamcha-entry" data-status={entry.status}>
      <tr className="print-roznamcha-head">
        <th scope="rowgroup" colSpan={4}>
          <EntryHead entry={entry} day={day} />
        </th>
      </tr>
      {entry.lines.map((line, index) => (
        <tr key={index}>
          <td className="print-num" data-align="num">
            <Code>{line.code}</Code>
          </td>
          <td data-align="text">
            <ScriptText>{line.name}</ScriptText>
            {line.narration === null || line.narration === '' ? null : (
              <span className="print-roznamcha-note">
                <Typed text={line.narration} />
              </span>
            )}
          </td>
          <td className="print-num" data-align="num">
            {line.dr === '' ? null : <Num>{line.dr}</Num>}
          </td>
          <td className="print-num" data-align="num">
            {line.cr === '' ? null : <Num>{line.cr}</Num>}
          </td>
        </tr>
      ))}
      <tr className="print-roznamcha-subtotal">
        <td />
        <td data-align="text">{l10n.getString('glossary-meezan')}</td>
        <td className="print-num" data-align="num">
          <Num>{entry.dr_total}</Num>
        </td>
        <td className="print-num" data-align="num">
          <Num>{entry.cr_total}</Num>
        </td>
      </tr>
    </tbody>
  );
}

/** One label and its figure of the top of the day. */
function Figure({ labelId, value }: { labelId: string; value: string }) {
  const { l10n } = useLocalization();
  return (
    <div className="print-fact">
      <dt>{l10n.getString(labelId)}</dt>
      <dd>
        <Num>{value}</Num>
      </dd>
    </div>
  );
}

/** The top of the day on paper: the cash, the check and the entries by type. */
function Top({ data }: { data: RoznamchaPrintData }) {
  const { l10n } = useLocalization();
  const { summary } = data;
  return (
    <>
      <dl className="print-facts">
        <Figure labelId="roznamcha-card-cash-start" value={summary.cash_start} />
        <Figure labelId="roznamcha-card-cash-in" value={summary.cash_in} />
        <Figure labelId="roznamcha-card-cash-out" value={summary.cash_out} />
        <Figure labelId="roznamcha-card-cash-end" value={summary.cash_end} />
      </dl>
      <p className="print-roznamcha-check" data-balanced={summary.balanced ? 'yes' : 'no'}>
        <span className="print-roznamcha-label">{l10n.getString('roznamcha-check-label')}</span>
        <span>
          {l10n.getString(summary.balanced ? 'roznamcha-check-equal' : 'roznamcha-check-different')}{' '}
          {summary.balanced ? '✓' : '⚠'}
        </span>
        <span>
          {l10n.getString('glossary-banaam')} <Num>{summary.dr_total}</Num>
        </span>
        <span>
          {l10n.getString('glossary-jama')} <Num>{summary.cr_total}</Num>
        </span>
        <span className="print-roznamcha-day-state">
          {l10n.getString(
            data.day_state === 'open' ? 'roznamcha-day-open' : 'roznamcha-day-closed',
          )}
        </span>
      </p>
      {summary.by_type.length === 0 ? null : (
        <ul className="print-roznamcha-types">
          {summary.by_type.map((type) => (
            <li key={type.entry_type}>
              {l10n.getString(typeMessageId(type.entry_type))} <Num>{type.count}</Num>
              {' · '}
              <Num>{type.total}</Num>
            </li>
          ))}
        </ul>
      )}
      {data.entry_type === null && !data.show_history ? null : (
        <p className="print-roznamcha-muted print-roznamcha-asked">
          {data.entry_type === null ? null : (
            <>
              <span>{l10n.getString('roznamcha-types-label')}</span>
              <span className="print-roznamcha-title">
                {l10n.getString(typeMessageId(data.entry_type))}
              </span>
            </>
          )}
          {data.show_history ? <span>{l10n.getString('roznamcha-show-history')}</span> : null}
        </p>
      )}
    </>
  );
}

function Body({ data }: { data: RoznamchaPrintData }) {
  const { l10n } = useLocalization();
  return (
    <div className="print-roznamcha">
      <section className="print-sheet">
        <PrintHeader header={data.frame.header} />
        <div className="print-roznamcha-top">
          <Top data={data} />
        </div>
        <table className="print-table print-roznamcha-day">
          <thead>
            <tr>
              <th scope="col" className="print-num print-roznamcha-code" data-align="num">
                {l10n.getString('report-col-code')}
              </th>
              <th scope="col" data-align="text">
                {l10n.getString('report-col-account')}
              </th>
              <th scope="col" className="print-num print-col-num" data-align="num">
                {l10n.getString('glossary-banaam')}
              </th>
              <th scope="col" className="print-num print-col-num" data-align="num">
                {l10n.getString('glossary-jama')}
              </th>
            </tr>
          </thead>
          {data.entries.map((entry, index) => (
            <EntryBody key={index} entry={entry} day={data.date} />
          ))}
          <tfoot>
            <tr>
              <td />
              <td data-align="text">{l10n.getString('roznamcha-print-day-total')}</td>
              <td className="print-num" data-align="num">
                <Num>{data.summary.dr_total}</Num>
              </td>
              <td className="print-num" data-align="num">
                <Num>{data.summary.cr_total}</Num>
              </td>
            </tr>
          </tfoot>
        </table>
        {/* On paper the footer is the page margin (print.css). This line is for the preview. */}
        <PrintScreenFooter footer={data.frame.footer} />
      </section>
    </div>
  );
}

interface RoznamchaPrintDocumentProps {
  data: RoznamchaPrintData;
  /** True in the hidden print window: the root takes the print language, direction and footer. */
  applyRoot?: boolean;
  ref?: Ref<HTMLDivElement>;
}

export function RoznamchaPrintDocument({
  data,
  applyRoot = false,
  ref,
}: RoznamchaPrintDocumentProps) {
  return (
    <PrintRoot
      frame={data.frame}
      paper={data.paper}
      applyRoot={applyRoot}
      {...(ref === undefined ? {} : { ref })}
    >
      <Body data={data} />
    </PrintRoot>
  );
}
