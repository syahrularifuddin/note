// @ts-nocheck -- run by Node directly; the app has no @types/node
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { decrypt, derive, encrypt, isKey } from '../src/lib/secret.ts';

const open = async (payload, key, passphrase) =>
	decrypt(payload, (await derive(key, passphrase)).aes);

test('a secret round-trips only with its own key and untouched payload', async () => {
	const text = 'pässword 🔑\nline two';
	const { payload, key, auth } = await encrypt(text);
	assert.equal(await open(payload, key), text);
	assert.equal(auth, undefined);
	assert.ok(isKey(key));
	assert.ok(!isKey(key.slice(0, -2)));
	assert.ok(!payload.includes(text));

	const other = await encrypt(text);
	assert.notEqual(other.payload, payload);
	await assert.rejects(open(payload, other.key));

	const flipped = payload[20] === 'A' ? 'B' : 'A';
	await assert.rejects(open(payload.slice(0, 20) + flipped + payload.slice(21), key));
});

test('a passphrase is needed on top of the link key', async () => {
	const { payload, key, auth } = await encrypt('hunter2', 'correct horse');
	assert.equal(await open(payload, key, 'correct horse'), 'hunter2');
	// The link key alone, or a wrong passphrase, opens nothing.
	await assert.rejects(open(payload, key));
	await assert.rejects(open(payload, key, 'wrong horse'));

	// The proof the server checks: stable for the right passphrase, a valid
	// 32-byte value, different for a wrong one, and not the link key itself.
	assert.equal((await derive(key, 'correct horse')).auth, auth);
	assert.ok(isKey(auth));
	assert.notEqual((await derive(key, 'wrong horse')).auth, auth);
	assert.notEqual(auth, key);
});
