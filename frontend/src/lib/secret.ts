// End-to-end encryption for one-time secret notes. The key is made here, goes
// into the share link's URL fragment, and is never sent to the server.

const toBase64Url = (bytes: Uint8Array) =>
	btoa(Array.from(bytes, (byte) => String.fromCharCode(byte)).join(''))
		.replace(/\+/g, '-')
		.replace(/\//g, '_')
		.replace(/=+$/, '');

const fromBase64Url = (text: string) =>
	Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), (char) => char.charCodeAt(0));

const IV_BYTES = 12;

const importKey = (raw: Uint8Array<ArrayBuffer>) =>
	crypto.subtle.importKey('raw', raw, 'AES-GCM', false, ['encrypt', 'decrypt']);

/** False for a truncated or mangled link, so a reveal is not wasted on it. */
export function isKey(key: string): boolean {
	try {
		return fromBase64Url(key).length === 32;
	} catch {
		return false;
	}
}

/** OWASP's 2023 floor for PBKDF2-HMAC-SHA256. */
const PBKDF2_ITERATIONS = 600_000;

/**
 * The AES key for a link key and optional passphrase. With a passphrase, both
 * are stretched together into the AES key plus a separate proof (`auth`) that
 * the server checks before it releases the ciphertext, so the link alone
 * neither decrypts the note nor downloads it for offline guessing.
 */
export async function derive(
	key: string,
	passphrase = ''
): Promise<{ aes: CryptoKey; auth?: string }> {
	const raw = fromBase64Url(key);
	if (!passphrase) return { aes: await importKey(raw) };
	const material = await crypto.subtle.importKey(
		'raw',
		new TextEncoder().encode(passphrase.normalize('NFKC')),
		'PBKDF2',
		false,
		['deriveBits']
	);
	const bits = new Uint8Array(
		await crypto.subtle.deriveBits(
			{ name: 'PBKDF2', hash: 'SHA-256', salt: raw, iterations: PBKDF2_ITERATIONS },
			material,
			512
		)
	);
	return { aes: await importKey(bits.slice(0, 32)), auth: toBase64Url(bits.slice(32)) };
}

export async function encrypt(
	text: string,
	passphrase = ''
): Promise<{ payload: string; key: string; auth?: string }> {
	const key = toBase64Url(crypto.getRandomValues(new Uint8Array(32)));
	const { aes, auth } = await derive(key, passphrase);
	const iv = crypto.getRandomValues(new Uint8Array(IV_BYTES));
	const sealed = await crypto.subtle.encrypt(
		{ name: 'AES-GCM', iv },
		aes,
		new TextEncoder().encode(text)
	);
	const payload = new Uint8Array(IV_BYTES + sealed.byteLength);
	payload.set(iv);
	payload.set(new Uint8Array(sealed), IV_BYTES);
	return { payload: toBase64Url(payload), key, auth };
}

/** Throws when the key is wrong or the payload was altered. */
export async function decrypt(payload: string, aes: CryptoKey): Promise<string> {
	const bytes = fromBase64Url(payload);
	const opened = await crypto.subtle.decrypt(
		{ name: 'AES-GCM', iv: bytes.subarray(0, IV_BYTES) },
		aes,
		bytes.subarray(IV_BYTES)
	);
	return new TextDecoder().decode(opened);
}
