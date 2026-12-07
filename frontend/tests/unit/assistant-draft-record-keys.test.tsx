// A record picked on an entry card is kept as its letter and id, and the backend's draft engine takes only its own letter
// for each list (`record_key_ok`): an expense head h, staff and a collector t, a city c, an اڈا d, a مارکہ m, an item i,
// a packing p. A key with any other letter is refused, so the app would not read the Owner's pick (plan 113 T4).

import { QueryClientProvider } from '@tanstack/react-query';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { MasterBox } from '../../src/features/assistant/draft/forms/boxes';
import * as searchApi from '../../src/shared/search/api';
import { useLanguageStore } from '../../src/shared/i18n';
import { newClient } from '../helpers/draft-forms';
import { renderIn } from '../helpers/render';

vi.mock('../../src/shared/search/api');
vi.mock('../../src/shared/urdu/api');

const LETTERS = [
  ['expense_head', 'h'],
  ['staff', 't'],
  ['collector', 't'],
  ['city', 'c'],
  ['adda', 'd'],
  ['marka', 'm'],
  ['item', 'i'],
  ['packing', 'p'],
] as const;

const HIT = {
  id: 12,
  kind: 'item' as const,
  code: '0012',
  name_ur: 'آم',
  name_en: 'Mango',
  extra_ur: '',
  extra_en: '',
  is_active: true,
  sold_by_weight: false,
};

describe('the key of a record picked on a card', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useLanguageStore.setState({ language: 'en' });
    vi.mocked(searchApi.searchMasters).mockResolvedValue([HIT]);
    vi.mocked(searchApi.searchRecent).mockResolvedValue([HIT]);
    vi.mocked(searchApi.searchTouch).mockResolvedValue(null);
  });

  it.each(LETTERS)('of the %s list starts with %s', async (scope, letter) => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    renderIn(
      'en',
      <QueryClientProvider client={newClient()}>
        <MasterBox
          name="box"
          labelId="cashbook-field-date"
          scope={scope}
          value=""
          onChange={onChange}
        />
      </QueryClientProvider>,
    );
    await user.click(screen.getByRole('combobox'));
    await user.click(await screen.findByRole('option', { name: /Mango/ }));
    await waitFor(() => {
      expect(onChange).toHaveBeenCalledWith('box', `${letter}12`);
    });
  });
});
