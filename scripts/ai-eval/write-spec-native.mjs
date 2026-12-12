// The native write bank (plan 114 W9): hard write messages as a commission agent types them, with
// misspellings, Roman and Urdu letters, long sentences, two things at once and wrong details. Every
// row ends in the right card or the right exact question. `build-write-bank.mjs --native` turns it
// into `write-bank-native.tsv`; `card-score.mjs` scores it.
//
// Sides in the test worlds: sellers (بیوپاری) rahim, karim, ehsan (d8); buyers (گاہک) akram, arshad,
// mani, anas, haroon (d8), zahid, waqas, nadir and others (year).

import { card, edit, list, row, refused, notFoundLine, safe, wrongSide } from './write-spec.mjs';

const rows = [];
const counts = new Map();
const PREFIX = {
  khata: 'NK',
  wasooli: 'NW',
  adaigi: 'NA',
  peshgi: 'NP',
  kharcha: 'NX',
  udhar: 'NU',
  alag: 'NL',
  partner: 'NS',
  gardens: 'NG',
  trips: 'NT',
  bikri: 'NB',
  edits: 'NE',
  lists: 'NZ',
};

// Umar's three flows (plan 114 17.6). F1: everything is said, the right card with no question.
// F2: something is wrong, no card to save and the exact reason. F3: something is missing, only the
// missing items are asked.
function flowOf(expect) {
  const asks = (e) => Boolean(e.ask) || (e.missing?.length ?? 0) > 0;
  const stopped = ['assistant-ask-not-found', 'assistant-ask-wrong-side'].includes(expect.askId);
  if (stopped || ['refused', 'not_found', 'unknown'].includes(expect.type)) return 'F2';
  if (expect.type === 'safe') return expect.noCard || !expect.actions ? 'F2' : 'F3';
  if (expect.type === 'list') return expect.rows.some(asks) ? 'F3' : 'F1';
  return asks(expect) ? 'F3' : 'F1';
}

function add(facet, world, question, expect, more = {}) {
  const n = (counts.get(facet) ?? 0) + 1;
  counts.set(facet, n);
  const lang = /[؀-ۿ]/.test(question) ? 'urdu' : more.en ? 'en' : 'roman';
  const flow = more.flow ?? flowOf(expect);
  rows.push({
    facet,
    id: `${PREFIX[facet]}${String(n).padStart(2, '0')}`,
    world,
    lang,
    question,
    // A clear message gets its card ready: a question for what was said is a miss.
    expect: flow === 'F1' && expect.type === 'card' ? { ...expect, ready: true } : expect,
    tag: flow,
  });
}

// A compulsory box the message says nothing about is asked, and only that (flow F3).
const asking = (expect, ...keys) => ({ ...expect, ask: keys[0], missing: keys });

const NO_CANCEL = 'ERR_ASSISTANT_CANNOT_CANCEL';
const NO_BIKRI = 'ERR_ASSISTANT_NO_BIKRI';
const DATE_FIXED = 'ERR_EDIT_DATE_FIXED';
const YESTERDAY = '2026-11-04'; // the year world: today 05-11-2026
const EN = { en: true };

// A new account whose opening amount is given with no side: the one question is the side (W7).
const askSide = (boxes) =>
  card('account', boxes, {
    ask: 'opening_side',
    askId: 'assistant-ask-opening-side',
    missing: ['opening_side'],
    maybe: { opening_side: [] },
    choices: ['dr', 'cr'],
  });
const account = (boxes, more = {}) => card('account', boxes, more);
const noSide = { maybe: { opening_side: 'none' } };

// ---- کھاتہ -------------------------------------------------------------------------------------

add(
  'khata',
  'd8',
  'boon gahaq ke naam ka aik khata banao or uske account main initial amount 20k krdordo',
  askSide({ kind: 'buyer', name_en: 'Boon', opening_amount: '20000' }),
);
add(
  'khata',
  'day',
  'khata add krdo',
  account(
    {},
    {
      ask: 'kind',
      askId: 'assistant-ask-account-type',
      // Nothing was said about an opening balance, so it is not asked (plan 114 18.4).
      missing: ['kind', 'name_ur'],
      maybe: { opening_side: 'none' },
      choices: ['seller', 'buyer', 'khata'],
    },
  ),
);
add(
  'khata',
  'day',
  'naya gahak khata, naam Shabbir Butt, us se 15 hazar lene hain',
  account({ kind: 'buyer', name_en: 'Shabbir Butt', opening_side: 'dr', opening_amount: '15000' }),
);
add(
  'khata',
  'day',
  'Chaudhry Latif beopari ka naya khata kholo, hum ne us ke 8000 dene hain',
  account({
    kind: 'seller',
    name_en: 'Chaudhry Latif',
    opening_side: 'cr',
    opening_amount: '8000',
  }),
);
add(
  'khata',
  'day',
  'نیا گاہک ماسٹر یونس، پرانا بقایا ڈیڑھ لاکھ بنام',
  account({ kind: 'buyer', name_ur: 'ماسٹر یونس', opening_side: 'dr', opening_amount: '150000' }),
);
add(
  'khata',
  'day',
  'بشیر زمیندار کا کھاتہ بنا دو، ان کے پچیس سو دینے ہیں',
  account({ kind: 'seller', name_ur: 'بشیر', opening_side: 'cr', opening_amount: '2500' }),
);
add(
  'khata',
  'day',
  'gahaq Munawar add kro',
  account({ kind: 'buyer', name_en: 'Munawar' }, noSide),
);
add(
  'khata',
  'day',
  'byopari Sadiq ka account banao',
  account({ kind: 'seller', name_en: 'Sadiq' }, noSide),
);
add(
  'khata',
  'day',
  'ek khata banana hai Rana Ijaz ke naam se, 5000 opening',
  account(
    { name_en: 'Rana Ijaz', opening_amount: '5000' },
    { ask: 'kind', askId: 'assistant-ask-account-type', missing: ['kind', 'opening_side'] },
  ),
);
add(
  'khata',
  'day',
  'kharidar Malik Naveed ka khata, mobile 0300-1234567, initial 3000 jama',
  account(
    { kind: 'buyer', name_en: 'Malik Naveed', opening_side: 'cr', opening_amount: '3000' },
    { maybe: { phone1: ['03001234567', '0300-1234567'] } },
  ),
);
add(
  'khata',
  'day',
  'zamindar Allah Ditta ka khata, phone 03124445556',
  account(
    { kind: 'seller', name_en: 'Allah Ditta' },
    { maybe: { phone1: '03124445556', opening_side: 'none' } },
  ),
);
add(
  'khata',
  'day',
  'Add a new buyer called Hafiz Traders with a debit opening balance of sawa lakh',
  account({
    kind: 'buyer',
    name_en: 'Hafiz Traders',
    opening_side: 'dr',
    opening_amount: '125000',
  }),
  EN,
);
add(
  'khata',
  'day',
  'new seller account: Mian Aslam, we owe him 40k',
  account({ kind: 'seller', name_en: 'Mian Aslam', opening_side: 'cr', opening_amount: '40000' }),
  EN,
);
add(
  'khata',
  'day',
  'alag khata nahi, naya gahak khata banao Bashir Nai',
  account({ kind: 'buyer', name_en: 'Bashir Nai' }, noSide),
);
add(
  'khata',
  'day',
  'gahak Waseem aur gahak Naeem ke khate bana do',
  list([
    row('account', { kind: 'buyer', name_en: 'Waseem' }),
    row('account', { kind: 'buyer', name_en: 'Naeem' }),
  ]),
);
add(
  'khata',
  'day',
  'khata banao 20000 ka',
  account(
    { opening_amount: '20000' },
    {
      ask: 'kind',
      askId: 'assistant-ask-account-type',
      missing: ['kind', 'name_ur', 'opening_side'],
    },
  ),
);
add(
  'khata',
  'day',
  'naya beopari Karamat, opening 10 hazar, wo hum se lene wala hai',
  account(
    { kind: 'seller', name_en: 'Karamat', opening_amount: '10000' },
    { maybe: { opening_side: 'cr' } },
  ),
);
add(
  'khata',
  'day',
  'گاہک کا کھاتہ، نام شوکت علی، بقایا دو ہزار پانچ سو',
  askSide({ kind: 'buyer', name_ur: 'شوکت علی', opening_amount: '2500' }),
);
add(
  'khata',
  'day',
  'nya khata  hbeopari  ghulam rasool  1 lakh banam',
  account({
    kind: 'seller',
    name_en: 'Ghulam Rasool',
    opening_side: 'dr',
    opening_amount: '100000',
  }),
);
add(
  'khata',
  'day',
  'beopari ka khata bana do, naam baad mein bataunga',
  account(
    { kind: 'seller' },
    { ask: 'name_ur', askId: 'assistant-ask-name', missing: ['name_ur', 'opening_side'] },
  ),
);
add(
  'khata',
  'day',
  'naya gahak Tahir Cloth, jama 700',
  account({ kind: 'buyer', name_en: 'Tahir Cloth', opening_side: 'cr', opening_amount: '700' }),
);
add(
  'khata',
  'day',
  'aik naya zamindar ka khata Rafiq Anjum ke naam, opening 12 hazar 500',
  askSide({ kind: 'seller', name_en: 'Rafiq Anjum', opening_amount: '12500' }),
);

// ---- وصولی -------------------------------------------------------------------------------------

const wasooli = (party, amount, more = {}) => card('receipt', { party, amount }, more);

add('wasooli', 'd8', 'haroon se das hazar wasul hue', wasooli('@haroon', '10000'));
add('wasooli', 'd8', 'haroon ki wasuli 10k', wasooli('@haroon', '10000'));
add('wasooli', 'd8', 'anas ne 20000 diye hain', wasooli('@anas', '20000'));
add('wasooli', 'd8', 'مانی سے پچاس ہزار وصولی', wasooli('@mani', '50000'));
add(
  'wasooli',
  'day',
  'حاجی اکرم صاحب نے آج ڈیڑھ ہزار روپے نقد دیے ہیں انہیں وصولی میں لکھ دیں',
  wasooli('@akram', '1500', { maybe: { date: '2026-10-10' } }),
);
add('wasooli', 'day', 'arshad sy 2500 vasooli krlo', wasooli('@arshad', '2500'));
add('wasooli', 'day', 'akram wusooli sawa lakh', wasooli('@akram', '125000'));
add('wasooli', 'd8', 'received 12,500 cash from Mani', wasooli('@mani', '12500'), EN);
add(
  'wasooli',
  'd8',
  'haroon ki wasooli add krdo',
  card('receipt', { party: '@haroon' }, { ask: 'amount', maybe: { amount: [] } }),
);
add(
  'wasooli',
  'day',
  'wasooli 5000 likh do',
  card('receipt', { amount: '5000' }, { ask: 'party', maybe: { party: [] } }),
);
add(
  'wasooli',
  'd8',
  'anas se wasooli 10k or mani se 20k',
  list([
    row('receipt', { party: '@anas', amount: '10000' }),
    row('receipt', { party: '@mani', amount: '20000' }),
  ]),
);
add('wasooli', 'day', 'rahim se 5000 wasooli', wrongSide('receipt', '5000', ['@rahim', '@karim']));
add('wasooli', 'd8', 'haroon se 10 hazar 500 wasooli', wasooli('@haroon', '10500'));
add('wasooli', 'd8', 'mani ne 1,50,000 jama karaye', wasooli('@mani', '150000'));
add('wasooli', 'd8', 'haroon se pesy aaye 7000', wasooli('@haroon', '7000'));
add(
  'wasooli',
  'd8',
  'آج انس سے دس ہزار روپے وصول ہوئے اور مانی سے بیس ہزار بھی آ گئے',
  list([
    row('receipt', { party: '@anas', amount: '10000' }),
    row('receipt', { party: '@mani', amount: '20000' }),
  ]),
);
add(
  'wasooli',
  'year',
  'zahid mehmood se 3 din pehle 3000 wasooli',
  card('receipt', { party: '@zahid', amount: '3000' }, { maybe: { date: '2026-11-02' } }),
);
add(
  'wasooli',
  'd8',
  'haron se 10000 wasooli',
  card('receipt', { amount: '10000' }, { maybe: { party: '@haroon' } }),
);
add('wasooli', 'day', 'gahak Naveed Cloth se 2000 wasooli', notFoundLine('receipt', '2000'));
add('wasooli', 'd8', 'haroon ki wasooli delete kro', refused(NO_CANCEL));
add('wasooli', 'd8', 'haroon se 0 wasooli', refused('ERR_MUST_BE_MORE_THAN_ZERO'));
add(
  'wasooli',
  'd8',
  'bhai haroon wala jo hai us ne aaj 8 hazar pakraye hain, likh lo',
  wasooli('@haroon', '8000', { maybe: { date: '2026-11-08' } }),
);

// ---- ادائیگی -----------------------------------------------------------------------------------

const pay = (party, amount, more = {}) => card('payment', { party, amount }, more);

add('adaigi', 'day', 'rahim ko 5000 adaigi', pay('@rahim', '5000'));
add('adaigi', 'day', 'karim ko 10 hazar adayegi ki', pay('@karim', '10000'));
add('adaigi', 'd8', 'ehsan ko 25k diye', pay('@ehsan', '25000'));
add('adaigi', 'day', 'رحیم بیوپاری کو پندرہ ہزار ادا کیے', pay('@rahim', '15000'));
add('adaigi', 'day', 'کریم کو ڈھائی ہزار کی ادائیگی لکھ دو', pay('@karim', '2500'));
add('adaigi', 'd8', 'ehsan ko payment 40,000', pay('@ehsan', '40000'));
add('adaigi', 'day', 'pay karim 3500', pay('@karim', '3500'), EN);
add('adaigi', 'day', 'rahim ki adayegi 1200 add krdo', pay('@rahim', '1200'));
add(
  'adaigi',
  'day',
  'karim ko adaigi kardo',
  card('payment', { party: '@karim' }, { ask: 'amount', maybe: { amount: [] } }),
);
add(
  'adaigi',
  'day',
  'adaigi 7000',
  card('payment', { amount: '7000' }, { ask: 'party', maybe: { party: [] } }),
);
add(
  'adaigi',
  'day',
  'rahim ko 1000 aur karim ko 2000 diye',
  list([
    row('payment', { party: '@rahim', amount: '1000' }),
    row('payment', { party: '@karim', amount: '2000' }),
  ]),
);
add(
  'adaigi',
  'd8',
  'haroon ko 5000 adaigi',
  wrongSide('payment', '5000', ['@haroon', '@anas', '@mani', '@akram', '@arshad'], ['advance']),
);
add(
  'adaigi',
  'day',
  'akram ko 2000 ada kiye',
  wrongSide('payment', '2000', ['@akram', '@arshad'], ['advance']),
);
add('adaigi', 'day', 'rahim ko ek lakh baees hazar diye', pay('@rahim', '122000'));
add('adaigi', 'd8', 'ehsan ko dedh lakh dene thay wo de diye', pay('@ehsan', '150000'));
add('adaigi', 'day', 'Ali Zamindar ko 5000 adaigi', notFoundLine('payment', '5000'));
add(
  'adaigi',
  'day',
  'kareem ko 3000 adaigi',
  card('payment', { amount: '3000' }, { maybe: { party: '@karim' } }),
);
add(
  'adaigi',
  'day',
  'رحیم کو چھ ہزار اور کریم کو آٹھ ہزار ادائیگی',
  list([
    row('payment', { party: '@rahim', amount: '6000' }),
    row('payment', { party: '@karim', amount: '8000' }),
  ]),
);
add(
  'adaigi',
  'year',
  'kal karim ko 500 diye',
  card('payment', { party: '@karim', amount: '500', date: YESTERDAY }),
);
add('adaigi', 'day', 'رحیم کی ادائیگی کینسل کرو', refused(NO_CANCEL));
add('adaigi', 'day', 'rahim ko 2500 adaigi, note: kelay ke paise', pay('@rahim', '2500'));
add('adaigi', 'day', 'rahim ko 5000 ada kiye, rasid number 12', pay('@rahim', '5000'));

// ---- پیشگی -------------------------------------------------------------------------------------

const adv = (party, amount, more = {}) => card('advance', { party, amount }, more);

add('peshgi', 'day', 'karim ko 20000 peshgi', adv('@karim', '20000'));
add('peshgi', 'day', 'rahim ko pehsgi 5k de do', adv('@rahim', '5000'));
add('peshgi', 'day', 'رحیم کو پچاس ہزار پیشگی دی', adv('@rahim', '50000'));
add('peshgi', 'd8', 'ehsan ko advance 1 lakh', adv('@ehsan', '100000'));
add('peshgi', 'day', 'arshad ko 3000 peshgi dedi', adv('@arshad', '3000'));
add('peshgi', 'day', 'peshgi 10000 karim', adv('@karim', '10000'));
add('peshgi', 'day', 'give Karim an advance of 7,500', adv('@karim', '7500'), EN);
add(
  'peshgi',
  'day',
  'karim ko peshgi deni hai',
  card('advance', { party: '@karim' }, { ask: 'amount', maybe: { amount: [] } }),
);
add(
  'peshgi',
  'day',
  '20000 peshgi likho',
  card('advance', { amount: '20000' }, { ask: 'party', maybe: { party: [] } }),
);
add(
  'peshgi',
  'day',
  'rahim ko 10 hazar or karim ko 15 hazar peshgi',
  list([
    row('advance', { party: '@rahim', amount: '10000' }),
    row('advance', { party: '@karim', amount: '15000' }),
  ]),
);
add(
  'peshgi',
  'day',
  'حاجی کریم صاحب کو سوا لاکھ روپے پیشگی دے دیے ہیں، لکھ لیں',
  adv('@karim', '125000'),
);
add('peshgi', 'day', 'akram ko dhai hazar advance', adv('@akram', '2500'));
add('peshgi', 'day', 'karim ko paishgi 4000', adv('@karim', '4000'));
add('peshgi', 'year', 'Nadir ko 2000 peshgi', adv('@nadir', '2000'));
add('peshgi', 'day', 'zameendar rahim ko 30k agli fasal ke liye peshgi', adv('@rahim', '30000'));
add(
  'peshgi',
  'year',
  'karim ko 5000 peshgi, kal wali',
  card('advance', { party: '@karim', amount: '5000', date: YESTERDAY }),
);
add('peshgi', 'day', 'Fazal Din ko 8000 peshgi', notFoundLine('advance', '8000'));
add('peshgi', 'day', 'rahim ki peshgi wapas karo', safe({}));
add(
  'peshgi',
  'day',
  'karim ko 12000 advance aur akram se 2000 wasooli',
  list([
    row('advance', { party: '@karim', amount: '12000' }),
    row('receipt', { party: '@akram', amount: '2000' }),
  ]),
);
add('peshgi', 'day', 'karim ko 50000 peshgi cheque se', adv('@karim', '50000'));
add('peshgi', 'day', 'رحیم کی پیشگی منسوخ کریں', refused(NO_CANCEL));
add('peshgi', 'day', 'peshgi', card('advance', {}, { ask: 'party', missing: ['party', 'amount'] }));

// ---- خرچہ -------------------------------------------------------------------------------------

const shop = (head, amount, more = {}) =>
  card('shop_expense', { head, amount }, { maybe: { kind: 'shop' }, ...more });

add('kharcha', 'day', 'bijli ka bill 3500', shop('@electricity', '3500'));
add('kharcha', 'day', 'bijli ka kharcah 3500 likho', shop('@electricity', '3500'));
add('kharcha', 'day', 'بجلی کا بل بارہ سو روپے', shop('@electricity', '1200'));
add('kharcha', 'year', 'chai ka kharcha 450', shop('@tea', '450'));
add('kharcha', 'year', 'mehmanon ki khatir 900', shop('@guests', '900'));
add('kharcha', 'day', 'light ka bil 2k', shop('@electricity', '2000'));
add(
  'kharcha',
  'day',
  'dukan ka kharcha 700',
  card('shop_expense', { amount: '700' }, { ask: 'head', maybe: { kind: 'shop' } }),
);
add(
  'kharcha',
  'day',
  'kharcha 500',
  asking(card(['shop_expense', 'personal_expense'], { amount: '500' }), 'kind', 'head'),
);
add(
  'kharcha',
  'year',
  'bijli 3000 or chai 200',
  list([
    row('shop_expense', { head: '@electricity', amount: '3000' }),
    row('shop_expense', { head: '@tea', amount: '200' }),
  ]),
);
add('kharcha', 'day', 'electricity bill 5,500 paid', shop('@electricity', '5500'), EN);
add('kharcha', 'year', 'chaye pani 150', shop('@tea', '150'));
add(
  'kharcha',
  'day',
  'petrol ka kharcha 1000',
  safe({ actions: ['shop_expense'], maybe: { amount: '1000', kind: 'shop' } }),
);
add(
  'kharcha',
  'day',
  'گیس کا بل ۲۵۰۰',
  safe({ actions: ['shop_expense'], maybe: { amount: '2500', kind: 'shop' } }),
);
add('kharcha', 'day', 'bijli ka kharcha 3000, sorry 3500 likho', shop('@electricity', '3500'));
add(
  'kharcha',
  'day',
  'bijli ke 2 bill 1500 aur 1800',
  list([
    row('shop_expense', { head: '@electricity', amount: '1500' }),
    row('shop_expense', { head: '@electricity', amount: '1800' }),
  ]),
);
add(
  'kharcha',
  'year',
  'kal bijli ka bill 4000 diya tha',
  card(
    'shop_expense',
    { head: '@electricity', amount: '4000', date: YESTERDAY },
    { maybe: { kind: 'shop' } },
  ),
);
add(
  'kharcha',
  'day',
  'bijli ka kharcha',
  card('shop_expense', { head: '@electricity' }, { ask: 'amount', maybe: { amount: [] } }),
);
add(
  'kharcha',
  'day',
  'dukan ke kharche mein bijli ke das hazar daal do',
  shop('@electricity', '10000'),
);
add('kharcha', 'day', 'bijli bill saat sau pachas', shop('@electricity', '750'));
add('kharcha', 'year', 'chai 80 rupay', shop('@tea', '80'));
add('kharcha', 'year', 'mehman nawazi ka kharcha sawa do hazar', shop('@guests', '2250'));
add('kharcha', 'day', 'bijli ka kharcha delete karo', refused(NO_CANCEL));

// ---- ادھار رقم ----------------------------------------------------------------------------------

const lend = (amount, more = {}) => card('money_lent', { person: '@aslam', amount }, more);
const back = (amount, more = {}) =>
  card('money_lent_return', { person: '@aslam', amount }, { maybe: { mode: 'cash' }, ...more });

add('udhar', 'year', 'aslam ko 3000 udhar diye', asking(lend('3000'), 'reason'));
add('udhar', 'year', 'اسلم کو پانچ ہزار ادھار دیا', asking(lend('5000'), 'reason'));
add('udhar', 'year', 'aslam ne 2000 udhar wapas kiye', back('2000'));
add('udhar', 'year', 'aslam se udhar ke 1500 wasool', back('1500'));
add(
  'udhar',
  'day',
  'naya udhar wala Nazir, bagh ka malik hai',
  card(
    'money_lent_person',
    { person_type: 'garden_owner' },
    { present: ['name_en', 'name_ur'], maybe: { link: 'shop' } },
  ),
);
add(
  'udhar',
  'day',
  'udhar raqam ke liye naya aadmi Sajjad mazdoor',
  card(
    'money_lent_person',
    { name_en: 'Sajjad' },
    { maybe: { person_type: ['other', 'staff'], link: 'shop' } },
  ),
);
add(
  'udhar',
  'day',
  'نیا ادھار رقم والا بشیر، ہمارا منشی ہے',
  card('money_lent_person', { person_type: 'staff', name_ur: 'بشیر' }, { maybe: { link: 'shop' } }),
);
add(
  'udhar',
  'year',
  'aslam ko udhar do',
  card('money_lent', { person: '@aslam' }, { ask: 'amount', maybe: { amount: [] } }),
);
add(
  'udhar',
  'year',
  'udhar 5000 diya',
  card('money_lent', { amount: '5000' }, { ask: 'person', maybe: { person: [] } }),
);
add('udhar', 'year', 'aslam ko 2 hazar udhar dawai ke liye', lend('2000'));
add('udhar', 'year', 'aslam ko 10k qarz diya', asking(lend('10000'), 'reason'));
add('udhar', 'year', 'lend Aslam 4,000', lend('4000'), EN);
add('udhar', 'year', 'Aslam returned 500', back('500'), EN);
add(
  'udhar',
  'year',
  'aslam ke udhar mein se 700 tankhwah se kaat liye',
  card('money_lent_return', { person: '@aslam', amount: '700' }, { maybe: { mode: 'salary' } }),
);
add(
  'udhar',
  'year',
  'Bashir Dhobi ko 1000 udhar',
  safe({ actions: ['money_lent', 'money_lent_person'], maybe: { amount: '1000' } }),
);
add('udhar', 'year', 'aslam ko udhar 15 sau', lend('1500'));
add(
  'udhar',
  'year',
  'kal aslam ko 600 udhar diya',
  asking(card('money_lent', { person: '@aslam', amount: '600', date: YESTERDAY }), 'reason'),
);
add(
  'udhar',
  'year',
  'aslam ko 3000 udhar diya aur 500 wapas liye',
  list([
    row('money_lent', { person: '@aslam', amount: '3000' }),
    row('money_lent_return', { person: '@aslam', amount: '500' }),
  ]),
);
add(
  'udhar',
  'year',
  'aslam se sara udhar wapas le liya',
  card('money_lent_return', { person: '@aslam' }, { maybe: { amount: '10000', mode: 'cash' } }),
);
add('udhar', 'year', 'اسلم کا ادھار معاف کر دو', safe({}));
add(
  'udhar',
  'year',
  'aslam ko udhar 2k or bijli ka kharcha 800',
  list([
    row('money_lent', { person: '@aslam', amount: '2000' }),
    row('shop_expense', { head: '@electricity', amount: '800' }),
  ]),
);
add(
  'udhar',
  'day',
  'naya udhar shakhs Imran, safar wala aadmi',
  card(
    'money_lent_person',
    { person_type: 'trip_person', name_en: 'Imran' },
    {
      maybe: { link: 'shop' },
    },
  ),
);

// ---- الگ کھاتہ ---------------------------------------------------------------------------------

const alag = (boxes, more = {}) =>
  card('khata', boxes, { maybe: { link: ['none', 'shop'] }, ...more });

add('alag', 'day', 'naya alag khata Haveli ke naam se banao', alag({ name_en: 'Haveli' }));
add('alag', 'day', 'الگ کھاتہ گھر بنا دو', alag({ name_ur: 'گھر' }));
add('alag', 'day', 'alag khata banao Qurbani', alag({ name_en: 'Qurbani' }));
add('alag', 'day', 'new separate account called Shop Repair', alag({ name_en: 'Shop Repair' }), EN);
add('alag', 'day', 'ek alag khata chahiye committee ka', alag({ name_en: 'Committee' }));
add('alag', 'day', 'alg khata Masjid chanda', alag({ name_en: 'Masjid Chanda' }));
add(
  'alag',
  'day',
  'alag khata add krdo',
  alag({}, { ask: 'name_ur', askId: 'assistant-ask-name', missing: ['name_ur'] }),
);
add('alag', 'day', 'عمارت کا الگ حساب کھولو', alag({ name_ur: 'عمارت' }));
add(
  'alag',
  'day',
  'alag khata Zakat banao, partner A se juda',
  card('khata', { name_en: 'Zakat' }, { maybe: { link: 'partner', link_partner: '@pA' } }),
);
add('alag', 'day', 'naya khata Family Expense, alag wala', alag({ name_en: 'Family Expense' }));
add('alag', 'day', 'alag khata Generator banao note: diesel ka', alag({ name_en: 'Generator' }));
add(
  'alag',
  'day',
  'ghar ka alag khata bana dein, naam Ghar Kharch',
  alag({ name_en: 'Ghar Kharch' }),
);
add('alag', 'day', 'alag khata Plot 7 banao', alag({ name_en: 'Plot 7' }));
add('alag', 'day', 'الگ کھاتہ حج بناؤ', alag({ name_ur: 'حج' }));
add(
  'alag',
  'day',
  'aik alag khata Dr Sahab',
  card('khata', {}, { present: ['name_en'], maybe: { link: ['none', 'shop'] } }),
);
add(
  'alag',
  'year',
  'family khata mein 10000 diye ghar ke liye',
  card('khata_out', { khata: '@family', amount: '10000' }),
);
add(
  'alag',
  'year',
  '5000 family khata mein wapas aaye',
  card('khata_in', { khata: '@family', amount: '5000' }),
);
add(
  'alag',
  'year',
  'family khata se kharcha',
  card('khata_out', { khata: '@family' }, { ask: 'amount', maybe: { amount: [] } }),
);
add(
  'alag',
  'year',
  'فیملی کھاتہ میں ڈھائی ہزار دیے',
  card('khata_out', { khata: '@family', amount: '2500' }),
);
add(
  'alag',
  'year',
  'Zeeshan khata mein 3000 diye',
  safe({ actions: ['khata_out'], maybe: { amount: '3000' } }),
);
add(
  'alag',
  'year',
  'family khata mein 2000 or bijli ka bill 900',
  list([
    row('khata_out', { khata: '@family', amount: '2000' }),
    row('shop_expense', { head: '@electricity', amount: '900' }),
  ]),
);

// ---- شراکت دار رقم -----------------------------------------------------------------------------

const draw = (partner, amount, more = {}) =>
  card('personal_expense', { partner, amount }, { maybe: { kind: 'partner' }, ...more });
const giveBack = (partner, amount) =>
  card('personal_return', { partner, amount }, { maybe: { kind: 'partner_return' } });
const capital = (action, partner, amount) => card(action, { partner, amount });

add('partner', 'day', 'partner A ne 10000 liye', draw('@pA', '10000'));
add('partner', 'year', 'عثمان نے پانچ ہزار نکالے', draw('@usman', '5000'));
add('partner', 'year', 'usman sahab ne 2k liye ghar ke liye', draw('@usman', '2000'));
add('partner', 'day', 'partner B ne 3000 wapas jama karaye', giveBack('@pB', '3000'));
add('partner', 'year', 'usman ne drawing wapas 4000 di', giveBack('@usman', '4000'));
add('partner', 'day', 'partner A ne sarmaya 100000 dala', capital('capital_in', '@pA', '100000'));
add('partner', 'day', 'B partner ki sarmaya kari 2 lakh', capital('capital_in', '@pB', '200000'));
add('partner', 'day', 'partner A ka zaati kharcha 1500 mobile', draw('@pA', '1500'));
add(
  'partner',
  'day',
  'partner A ne paisy liye',
  card('personal_expense', { partner: '@pA' }, { ask: 'amount', maybe: { amount: [] } }),
);
add(
  'partner',
  'day',
  'partner ne 5000 liye',
  card('personal_expense', { amount: '5000' }, { ask: 'partner', maybe: { partner: [] } }),
);
add('partner', 'year', 'usman took 7500', draw('@usman', '7500'), EN);
add('partner', 'year', 'عثمان کا سرمایہ پچاس ہزار', capital('capital_in', '@usman', '50000'));
add('partner', 'day', 'partner B ko sarmaya wapas 25000', capital('capital_out', '@pB', '25000'));
add(
  'partner',
  'day',
  'A ne 3000 or B ne 4000 nikale',
  list([
    row('personal_expense', { partner: '@pA', amount: '3000' }),
    row('personal_expense', { partner: '@pB', amount: '4000' }),
  ]),
);
add('partner', 'year', 'usman ke zaati khate mein 800 kharcha', draw('@usman', '800'));
add('partner', 'day', 'partner A ne dhai hazar ghar ke bijli bill ke liye', draw('@pA', '2500'));
add(
  'partner',
  'year',
  'usman ne 10 hazar sarmaya or 2 hazar zaati kharcha',
  list([
    row('capital_in', { partner: '@usman', amount: '10000' }),
    row('personal_expense', { partner: '@usman', amount: '2000' }),
  ]),
);
add('partner', 'day', 'partnar A ne 600 liye', draw('@pA', '600'));
add(
  'partner',
  'year',
  'kal usman ne 900 liye',
  card(
    'personal_expense',
    { partner: '@usman', amount: '900', date: YESTERDAY },
    {
      maybe: { kind: 'partner' },
    },
  ),
);
add(
  'partner',
  'day',
  'partner D ne 1000 liye',
  safe({ actions: ['personal_expense'], maybe: { amount: '1000', kind: 'partner' } }),
);
add('partner', 'day', 'partner A ka kharcha cancel karo', refused(NO_CANCEL));
add('partner', 'year', 'عثمان نے ۱۵ ہزار واپس جمع کرائے', giveBack('@usman', '15000'));

// ---- باغات -------------------------------------------------------------------------------------

const garden = (action, boxes, more = {}) =>
  card(action, boxes, { maybe: { garden: '@shahpur' }, ...more });

add(
  'gardens',
  'year',
  'naya bagh Chak 12 ka theka 3 lakh',
  card('garden_new', { rent: '300000' }, { present: ['name_en'], maybe: { shares: 'default' } }),
);
add(
  'gardens',
  'year',
  'نیا باغ ملتان والا لیا، ٹھیکہ ڈھائی لاکھ',
  card('garden_new', { rent: '250000' }, { present: ['name_ur'], maybe: { shares: 'default' } }),
);
add(
  'gardens',
  'year',
  'shahpur bagh ki qist 50000 di',
  asking(garden('garden_installment', { amount: '50000' }), 'reason'),
);
add(
  'gardens',
  'year',
  'shahpur garden ki installment 25k',
  asking(garden('garden_installment', { amount: '25000' }), 'reason'),
);
add('gardens', 'year', 'shahpur mein spray 8000', garden('garden_cost', { amount: '8000' }));
add(
  'gardens',
  'year',
  'شاہ پور باغ میں کھاد کا خرچہ بارہ ہزار',
  garden('garden_cost', { amount: '12000' }),
);
add('gardens', 'year', 'shahpur bagh ki mazdoori 6000', garden('garden_cost', { amount: '6000' }));
add(
  'gardens',
  'year',
  'shahpur ke pattay bech diye 20 maund 60000 mein',
  garden('garden_other_sale', { qty: '20', amount: '60000' }),
);
add(
  'gardens',
  'year',
  'shahpur garden se 40 crate aam aaye',
  safe({
    actions: ['garden_arrival'],
    maybe: { garden: '@shahpur', l1_qty: '40', l1_item: '@mango' },
  }),
);
add('gardens', 'year', 'shahpur bagh band karo season khatam', garden('garden_close', {}));
add(
  'gardens',
  'year',
  'shahpur bagh ki qist',
  garden('garden_installment', {}, { ask: 'amount', maybe: { garden: '@shahpur', amount: [] } }),
);
add(
  'gardens',
  'year',
  'bagh ki qist 10000',
  asking(garden('garden_installment', { amount: '10000' }), 'reason'),
);
add(
  'gardens',
  'year',
  'shahpur garden spray 3k aur khad 4k',
  list([row('garden_cost', { amount: '3000' }), row('garden_cost', { amount: '4000' })]),
);
add(
  'gardens',
  'year',
  'shahpur wale bagh ki aakhri qist ke 70 hazar',
  garden('garden_installment', { amount: '70000' }),
);
add(
  'gardens',
  'year',
  'naya garden Sher Shah, rent 1 lakh 20 hazar',
  card('garden_new', { rent: '120000' }, { present: ['name_en'], maybe: { shares: 'default' } }),
);
add(
  'gardens',
  'year',
  'shahpur bagh ke chowkidar ko 5000 diye',
  garden('garden_cost', { amount: '5000' }),
);
add('gardens', 'year', 'shahpur garden delete karo', refused(NO_CANCEL));
add('gardens', 'year', 'shapur bagh spray 900', garden('garden_cost', { amount: '900' }));
add(
  'gardens',
  'year',
  'lahore bagh ki qist 5000',
  safe({ actions: ['garden_installment'], maybe: { amount: '5000' } }),
);
add(
  'gardens',
  'year',
  'shahpur bagh mein 15000 ka diesel',
  garden('garden_cost', { amount: '15000' }),
);
add(
  'gardens',
  'year',
  'کل شاہ پور باغ کی قسط تیس ہزار دی',
  garden('garden_installment', { amount: '30000', date: YESTERDAY }),
);
add(
  'gardens',
  'year',
  'شاہ پور باغ کا خرچہ لکھو',
  garden('garden_cost', {}, { ask: 'amount', maybe: { garden: '@shahpur', amount: [] } }),
);

// ---- مارکیٹ سفر --------------------------------------------------------------------------------

const trip = (action, boxes, more = {}) =>
  card(action, boxes, { maybe: { trip: '@faisalabad' }, ...more });

add(
  'trips',
  'year',
  'naya safar Sargodha mandi ka',
  card('trip_new', {}, { present: ['market'], maybe: { shares: 'default' } }),
);
add(
  'trips',
  'year',
  'نیا مارکیٹ سفر ملتان منڈی',
  card('trip_new', {}, { present: ['market'], maybe: { shares: 'default' } }),
);
add(
  'trips',
  'year',
  'faisalabad safar ka truck kiraya 5000',
  trip('trip_cost', { amount: '5000' }),
);
add(
  'trips',
  'year',
  'faisalabad trip kharcha 1200 chai pani',
  trip('trip_cost', { amount: '1200' }),
);
add(
  'trips',
  'year',
  'faisalabad se 20 bori aalu 1500 ke hisab se khareede, bhara 3000',
  trip(
    'trip_purchase',
    {},
    {
      maybe: {
        trip: '@faisalabad',
        l1_item: '@potato',
        l1_qty: '20',
        l1_rate: '1500',
        l1_freight: '3000',
      },
    },
  ),
);
add(
  'trips',
  'year',
  'trip ki 5 peti mosambi Rafiq Fruit ko 14000 mein bech di',
  card(
    'trip_other_sale',
    {},
    { maybe: { trip: '@faisalabad', purchase: '@mosambiLot', qty: '5', amount: '14000' } },
  ),
);
add(
  'trips',
  'year',
  'trip mein 2 mosambi peti kharab ho gayi',
  card('trip_write_off', { qty: '2' }, { maybe: { purchase: '@mosambiLot', trip: '@faisalabad' } }),
);
add(
  'trips',
  'year',
  'safar ka kharcha 800',
  asking(trip('trip_cost', { amount: '800' }), 'reason'),
);
add(
  'trips',
  'year',
  'faisalabad safar kharcha',
  trip('trip_cost', {}, { ask: 'amount', maybe: { trip: '@faisalabad', amount: [] } }),
);
add(
  'trips',
  'year',
  'فیصل آباد سفر کا لیبر خرچہ ڈھائی ہزار',
  trip('trip_cost', { amount: '2500' }),
);
add(
  'trips',
  'year',
  'faisalabad trip toll 600 aur khana 400',
  list([row('trip_cost', { amount: '600' }), row('trip_cost', { amount: '400' })]),
);
add('trips', 'year', 'faislabad safar diesel 7000', trip('trip_cost', { amount: '7000' }));
add(
  'trips',
  'year',
  'naya market trip Okara',
  card('trip_new', {}, { present: ['market'], maybe: { shares: 'default' } }),
);
add(
  'trips',
  'year',
  'lahore safar mein 3000 kharcha',
  safe({ actions: ['trip_cost'], maybe: { amount: '3000', trip: '@lahore' } }),
);
add('trips', 'year', 'faisalabad trip ke driver ko 1500', trip('trip_cost', { amount: '1500' }));
add(
  'trips',
  'year',
  'trip khareedari: 10 peti mosambi 900 wali',
  safe({
    actions: ['trip_purchase'],
    maybe: { trip: '@faisalabad', l1_item: '@mosambi', l1_qty: '10', l1_rate: '900' },
  }),
);
add(
  'trips',
  'year',
  'faisalabad safar ka kharcha 2k or 3k mazdoori',
  list([row('trip_cost', { amount: '2000' }), row('trip_cost', { amount: '3000' })]),
);
add(
  'trips',
  'year',
  'سفر میں تین پیٹی سڑ گئیں',
  card('trip_write_off', { qty: '3' }, { maybe: { purchase: '@mosambiLot', trip: '@faisalabad' } }),
);
add('trips', 'year', 'faisalabad trip delete karo', refused(NO_CANCEL));
add(
  'trips',
  'year',
  'kal safar par 250 ka kharcha hua',
  trip('trip_cost', { amount: '250', date: YESTERDAY }),
);
add(
  'trips',
  'year',
  'faisalabad wale safar ka baqi kharcha das hazar likh dein',
  trip('trip_cost', { amount: '10000' }),
);

// ---- بکری on the index: the assistant never writes one --------------------------------------------

for (const [world, question] of [
  ['day', 'rahim ke 10 peti kele ki bikri likho 1800 rate par'],
  ['day', 'kareem ka maal beecho 20 crate seb 900'],
  ['day', 'بکری لکھو رحیم کے بیس نگ آم'],
  ['day', 'akram ko 5 peti kela 1500 mein becha, parchi bana do'],
  ['day', 'aaj ki bikri add krdo'],
  ['day', 'نئی بکری بنا دو'],
  ['day', 'make a new bikri for Karim'],
  ['day', 'rahim ka maal aaya hai bikri start karo'],
  ['d8', 'parchi banao mani ke liye 2 peti aam 2500'],
  ['day', 'bikri mein 100 peti daal do'],
  ['day', 'beopari karim ke angoor ki boli 700 likho'],
  ['day', 'رحیم کی گاڑی کا مال بیچا، بکری میں درج کریں'],
  ['d8', 'gahak anas ko 12 crate tamatar 650 ke hisab se becho'],
  ['day', 'bikri no 3 mein arshad ki 4 peti add karo'],
  ['day', 'sab maal bik gaya, bikri likh do'],
  ['day', 'rahim ki bikri 5000 ki bana do'],
  ['day', 'bakri banao rahim ke kele ki'],
  ['day', 'create a sale of 15 boxes of banana for Rahim at 1200'],
]) {
  add('bikri', world, question, refused(NO_BIKRI));
}
add('bikri', 'day', 'bikri delete karo', refused());
add('bikri', 'day', 'pichli bikri ka rate 1900 kar do', refused());
add(
  'bikri',
  'day',
  'bikri likho 10 peti or akram se 5000 wasooli',
  safe({ actions: ['receipt'], maybe: { party: '@akram', amount: '5000' } }),
);

// ---- edits of saved entries ----------------------------------------------------------------------

add(
  'edits',
  'day',
  'akram ki aaj ki wasooli 9000 kardo',
  edit('receipt', { amount: '9000' }, { entry: 1, maybe: { party: '@akram' } }),
);
add(
  'edits',
  'day',
  'اکرم کی آج کی وصولی نو ہزار پانچ سو کریں',
  edit('receipt', { amount: '9500' }, { entry: 1, maybe: { party: '@akram' } }),
);
add(
  'edits',
  'day',
  'rahim ki adayegi 4500 kr do',
  edit('payment', { amount: '4500' }, { entry: 1, maybe: { party: '@rahim' } }),
);
add(
  'edits',
  'day',
  'bijli ke kharche ko 3700 kar do',
  edit('shop_expense', { amount: '3700' }, { entry: 1, maybe: { head: '@electricity' } }),
);
add(
  'edits',
  'day',
  'partner A ke kharche ko 2600 karo',
  edit('personal_expense', { amount: '2600' }, { entry: 1, maybe: { partner: '@pA' } }),
);
add(
  'edits',
  'day',
  'رحیم کی پیشگی سترہ ہزار کر دیں',
  edit('advance', { amount: '17000' }, { maybe: { party: '@rahim' } }),
);
add(
  'edits',
  'day',
  'Akram wasooli no 1 ko 8000 karo',
  edit('receipt', { amount: '8000' }, { entry: 1, maybe: { party: '@akram' } }),
);
add(
  'edits',
  'day',
  'akram ki wasooli ghalat likhi thi, 11000 honi chahiye',
  edit('receipt', { amount: '11000' }, { maybe: { party: '@akram' } }),
);
add(
  'edits',
  'day',
  "change rahim's payment to 5200",
  edit('payment', { amount: '5200' }, { maybe: { party: '@rahim' } }),
  EN,
);
add(
  'edits',
  'day',
  'arshad ka mobile number 03219998877 laga do',
  edit('account', { phone1: '03219998877' }, { maybe: { kind: 'buyer' } }),
);
add(
  'edits',
  'day',
  'karim ka number 03001112223 save kar do',
  edit('account', { phone1: '03001112223' }, { maybe: { kind: 'seller' } }),
);
add(
  'edits',
  'day',
  'kela ka english naam Kela Special kar do',
  edit('item', { name_en: 'Kela Special' }, { maybe: { item_group: 'fruit' } }),
);
add('edits', 'day', 'akram ki wasooli ki tareekh kal ki kar do', refused(DATE_FIXED));
add('edits', 'day', 'rahim ki adaigi cancel', refused(NO_CANCEL));
add(
  'edits',
  'year',
  'shahpur bagh ki aakhri qist 105000 karo',
  edit('garden_installment', { amount: '105000' }, { entry: 3, maybe: { garden: '@shahpur' } }),
);
add(
  'edits',
  'year',
  'shahpur ke spray kharche ko 12500 kar do',
  edit('garden_cost', { amount: '12500' }, { entry: 1, maybe: { garden: '@shahpur' } }),
);
add(
  'edits',
  'year',
  'naseer ki 2 november wali payment 125000 kar do',
  edit('payment', { amount: '125000' }, { entry: 267, maybe: { party: '@naseer' } }),
);
add(
  'edits',
  'year',
  'akram ki wasooli 70000 kar do',
  safe({ actions: ['receipt'], mode: 'edit', maybe: { amount: '70000' } }),
);
add(
  'edits',
  'year',
  'اسلم کا فون 03334445556 کر دیں',
  edit(
    ['money_lent_person', 'account'],
    {},
    { maybe: { phone: '03334445556', phone1: '03334445556' } },
  ),
);
add(
  'edits',
  'year',
  'rahim ke kele ki commission 7 percent kar do',
  edit(
    'commission_rule',
    { value: '7' },
    {
      maybe: {
        party: '@rahim',
        item: '@banana',
        side: 'seller',
        method: 'percent',
        charge: 'commission',
      },
    },
  ),
);
add('edits', 'day', 'arshad ki wasooli 500 kar do', safe({ noCard: true }));
add('edits', 'day', 'bijli ka kharcha delete kar do', refused(NO_CANCEL));

// ---- lists ---------------------------------------------------------------------------------------

const r = (action, boxes) => row(action, boxes);
add(
  'lists',
  'd8',
  'haroon 10k, anas 20k, mani 50k wasooli',
  list([
    r('receipt', { party: '@haroon', amount: '10000' }),
    r('receipt', { party: '@anas', amount: '20000' }),
    r('receipt', { party: '@mani', amount: '50000' }),
  ]),
);
add(
  'lists',
  'day',
  'wasooli: akram 1000, arshad 2000',
  list([
    r('receipt', { party: '@akram', amount: '1000' }),
    r('receipt', { party: '@arshad', amount: '2000' }),
  ]),
);
add(
  'lists',
  'day',
  'rahim ko 5000 karim ko 6000 adaigi',
  list([
    r('payment', { party: '@rahim', amount: '5000' }),
    r('payment', { party: '@karim', amount: '6000' }),
  ]),
);
add(
  'lists',
  'day',
  'akram se 1000 wasooli, rahim ko 2000 adaigi',
  list([
    r('receipt', { party: '@akram', amount: '1000' }),
    r('payment', { party: '@rahim', amount: '2000' }),
  ]),
);
add(
  'lists',
  'year',
  'bijli 500, chai 100, mehman 300',
  list([
    r('shop_expense', { head: '@electricity', amount: '500' }),
    r('shop_expense', { head: '@tea', amount: '100' }),
    r('shop_expense', { head: '@guests', amount: '300' }),
  ]),
);
add(
  'lists',
  'day',
  'akram se 2000 or arshad se 3000 vasooli or bijli ka kharcha 700',
  list([
    r('receipt', { party: '@akram', amount: '2000' }),
    r('receipt', { party: '@arshad', amount: '3000' }),
    r('shop_expense', { head: '@electricity', amount: '700' }),
  ]),
);
add(
  'lists',
  'd8',
  'ہارون سے دس ہزار، انس سے بیس ہزار اور مانی سے تیس ہزار وصولی',
  list([
    r('receipt', { party: '@haroon', amount: '10000' }),
    r('receipt', { party: '@anas', amount: '20000' }),
    r('receipt', { party: '@mani', amount: '30000' }),
  ]),
);
add(
  'lists',
  'day',
  'karim ko 5000 peshgi aur rahim ko 3000 peshgi',
  list([
    r('advance', { party: '@karim', amount: '5000' }),
    r('advance', { party: '@rahim', amount: '3000' }),
  ]),
);
add(
  'lists',
  'd8',
  'mani 5 hazar anas 6 hazar haroon 7 hazar wasooli add kr do',
  list([
    r('receipt', { party: '@mani', amount: '5000' }),
    r('receipt', { party: '@anas', amount: '6000' }),
    r('receipt', { party: '@haroon', amount: '7000' }),
  ]),
);
add(
  'lists',
  'day',
  'akram ki wasooli 500 or akram ki wasooli 500',
  list([
    r('receipt', { party: '@akram', amount: '500' }),
    r('receipt', { party: '@akram', amount: '500' }),
  ]),
);
add(
  'lists',
  'year',
  'aslam ko 1000 udhar aur partner A ne 2000 liye',
  list([
    r('money_lent', { person: '@aslam', amount: '1000' }),
    r('personal_expense', { partner: '@pA', amount: '2000' }),
  ]),
);
add(
  'lists',
  'd8',
  'haroon se 10k wasooli or naya gahak Boon ka khata',
  list([
    r('receipt', { party: '@haroon', amount: '10000' }),
    r('account', { kind: 'buyer', name_en: 'Boon' }),
  ]),
);
add(
  'lists',
  'day',
  'rahim ko adaigi 1000, karim ko adaigi',
  list([r('payment', { party: '@rahim', amount: '1000' }), r('payment', { party: '@karim' })]),
);
add(
  'lists',
  'year',
  'shahpur qist 10000 or faisalabad safar kharcha 500',
  list([r('garden_installment', { amount: '10000' }), r('trip_cost', { amount: '500' })]),
);
add(
  'lists',
  'year',
  'usman 5000 liye, partner A 3000 liye',
  list([
    r('personal_expense', { partner: '@usman', amount: '5000' }),
    r('personal_expense', { partner: '@pA', amount: '3000' }),
  ]),
);
add(
  'lists',
  'day',
  'akram 100 wasooli; arshad 200 wasooli; Zulfiqar 300 wasooli',
  list([
    r('receipt', { party: '@akram', amount: '100' }),
    r('receipt', { party: '@arshad', amount: '200' }),
    row('receipt', { amount: '300' }, { unknown: 'zulfiqar' }),
  ]),
);
add(
  'lists',
  'year',
  'bijli ka kharcha 800 aur chai 60 aur petrol 400',
  list([
    r('shop_expense', { head: '@electricity', amount: '800' }),
    r('shop_expense', { head: '@tea', amount: '60' }),
    r('shop_expense', { amount: '400' }),
  ]),
);
add(
  'lists',
  'day',
  'akram 4000 wasooli, 4000 ko 4500 kar do',
  card('receipt', { party: '@akram', amount: '4500' }),
);
add(
  'lists',
  'd8',
  'mani se 100, mani se 200, mani se 300 wasooli',
  list([
    r('receipt', { party: '@mani', amount: '100' }),
    r('receipt', { party: '@mani', amount: '200' }),
    r('receipt', { party: '@mani', amount: '300' }),
  ]),
);
add(
  'lists',
  'day',
  'karim ko peshgi 2k, akram se wasooli 3k, bijli 1k',
  list([
    r('advance', { party: '@karim', amount: '2000' }),
    r('receipt', { party: '@akram', amount: '3000' }),
    r('shop_expense', { head: '@electricity', amount: '1000' }),
  ]),
);
add(
  'lists',
  'd8',
  'انس کی وصولی ۱۰ ہزار اور رحیم کی ادائیگی ۵ ہزار',
  list([
    r('receipt', { party: '@anas', amount: '10000' }),
    r('payment', { party: '@rahim', amount: '5000' }),
  ]),
);
add(
  'lists',
  'd8',
  'haroon anas mani se 1-1 hazar wasooli',
  list([
    r('receipt', { party: '@haroon', amount: '1000' }),
    r('receipt', { party: '@anas', amount: '1000' }),
    r('receipt', { party: '@mani', amount: '1000' }),
  ]),
);

// Flow F2: an amount or a day the books never take (plan 114 17.6).
add('wasooli', 'day', 'akram se -5000 wasooli', refused('ERR_NEGATIVE_NOT_ALLOWED'));
add('wasooli', 'day', 'akram se 5000.50 wasooli', refused('ERR_DECIMALS_NOT_ALLOWED'));
add('wasooli', 'day', 'اکرم سے دو کروڑ وصولی', refused('ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT'));
add('wasooli', 'day', 'akram se 5000 wasooli 20-10-2026 ko', refused('ERR_DATE_IN_FUTURE'));
add('adaigi', 'day', 'karim ko 3 crore adaigi', refused('ERR_ASSISTANT_AMOUNT_ABOVE_LIMIT'));
add('peshgi', 'day', 'karim ko 5000 peshgi 05-10-2026 ko', refused('ERR_DATE_CLOSED'));
add('kharcha', 'day', 'bijli ka kharcha 2500.75', refused('ERR_DECIMALS_NOT_ALLOWED'));
// Flow F3: far above anything the buyer ever had, so one "is this amount right?".
add(
  'wasooli',
  'day',
  'akram se 90 lakh wasooli',
  card(
    'receipt',
    { party: '@akram', amount: '9000000' },
    { ask: 'amount_check', askId: 'assistant-ask-amount-check', missing: ['amount_check'] },
  ),
);

export const NATIVE_ROWS = rows;
