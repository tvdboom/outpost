const assert = require('node:assert/strict');
const { createReadStream } = require('node:fs');
const { mkdir } = require('node:fs/promises');
const { createServer } = require('node:http');
const { extname, resolve, sep } = require('node:path');
const { decode } = require('cbor-x');
const { chromium } = require('playwright');

const root = resolve(process.argv[2] || 'dist/outpost-html');
const output = resolve(process.argv[3] || 'target/playwright-check');
const contentTypes = {
    '.html': 'text/html',
    '.js': 'text/javascript',
    '.jpg': 'image/jpeg',
    '.ogg': 'audio/ogg',
    '.png': 'image/png',
    '.wasm': 'application/wasm',
    '.wgsl': 'text/plain',
};
const server = createServer((request, response) => {
    const url = new URL(request.url, 'http://127.0.0.1');
    const path = resolve(root, `.${decodeURIComponent(url.pathname)}`);
    const file = path === root ? resolve(root, 'index.html') : path;
    if (!file.startsWith(`${root}${sep}`)) {
        response.writeHead(403).end();
        return;
    }
    const stream = createReadStream(file);
    stream.on('open', () => {
        response.setHeader('content-type', contentTypes[extname(file)] || 'application/octet-stream');
        stream.pipe(response);
    });
    stream.on('error', () => response.writeHead(404).end());
});

function battleFromAutosave(value) {
    const bytes = Buffer.from(value, 'base64');
    assert.equal(bytes.subarray(0, 8).toString(), 'OUTPOST\0');
    return decode(bytes.subarray(8)).battle;
}

async function playOutpost() {
    await mkdir(output, { recursive: true });
    await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
    const browser = await chromium.launch({
        channel: process.env.PLAYWRIGHT_CHANNEL || (process.platform === 'win32' ? 'msedge' : undefined),
        args: ['--mute-audio', '--enable-unsafe-swiftshader', '--use-gl=angle', '--use-angle=swiftshader'],
    });
    try {
        const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
        const errors = [];
        page.on('pageerror', (error) => {
            if (!error.message.includes('Using exceptions for control flow')) errors.push(error.message);
        });
        page.on('response', (response) => {
            if (response.status() >= 400) errors.push(`${response.status()} ${response.url()}`);
        });
        await page.addInitScript(() => localStorage.setItem('outpost.autosave.enabled', 'true'));
        await page.goto(`http://127.0.0.1:${server.address().port}/`);
        await page.getByRole('button', { name: 'Play Outpost' }).click({ timeout: 30000 });
        await page.locator('#launch').waitFor({ state: 'hidden' });

        // The game renders these controls on its canvas at the fixed test viewport.
        await page.waitForTimeout(5000);
        await page.mouse.click(640, 357);
        await page.waitForTimeout(700);
        await page.mouse.click(478, 440);
        const firstSave = await page.waitForFunction(() => localStorage.getItem('outpost.autosave'), undefined, { timeout: 40000 });
        const encodedFirst = await firstSave.jsonValue();
        const first = battleFromAutosave(encodedFirst);
        assert.equal(first.night, 1);
        assert.equal(first.local_side, 'Outpost');

        await page.waitForTimeout(2000);
        await page.mouse.click(427, 103);
        await page.waitForTimeout(450);
        await page.mouse.click(580, 105);
        await page.waitForTimeout(600);
        await page.screenshot({ path: resolve(output, 'outpost-preparation.png') });
        await page.mouse.click(1130, 850);
        await page.waitForTimeout(3300);
        await page.screenshot({ path: resolve(output, 'outpost-night.png') });
        for (let step = 0; step < 3; step++) {
            await page.keyboard.press('Control+ArrowRight');
            await page.waitForTimeout(200);
        }

        const nextSave = await page.waitForFunction((initial) => {
            const current = localStorage.getItem('outpost.autosave');
            return current && current !== initial && current;
        }, encodedFirst, { timeout: 120000 });
        const second = battleFromAutosave(await nextSave.jsonValue());
        assert.equal(second.night, 2);
        assert.equal(second.phase, 'Day');
        const mounted = (battle) => battle.mounts.filter((mount) => mount.gun === 'MachineGun').length;
        assert.equal(mounted(second), mounted(first) + 1);
        assert.deepEqual(errors, []);
        await page.screenshot({ path: resolve(output, 'outpost-dawn.png') });
        console.log('Outpost bought a machine gun, cleared Night 1, and autosaved on Day 2.');
    } finally {
        await browser.close();
    }
}

playOutpost().catch((error) => {
    console.error(error);
    process.exitCode = 1;
}).finally(() => server.close());
