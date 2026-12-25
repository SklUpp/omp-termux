import { afterEach, describe, expect, it, vi } from "bun:test";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";
import { linkOrCopyFile, linkOrCopyFileSync, moveFileAcrossDevices } from "@oh-my-pi/pi-coding-agent/utils/atomic-file";

const dirs: string[] = [];

async function makeDir(): Promise<string> {
	const dir = await fs.promises.mkdtemp(path.join(os.tmpdir(), "omp-link-fallback-"));
	dirs.push(dir);
	return dir;
}

function fsError(code: string, message: string): NodeJS.ErrnoException {
	return Object.assign(new Error(`${code}: ${message}`), { code });
}

afterEach(async () => {
	vi.restoreAllMocks();
	await Promise.all(dirs.splice(0).map(dir => fs.promises.rm(dir, { recursive: true, force: true })));
});

describe("Android hardlink fallbacks", () => {
	it("publishes an exclusive copy when link is denied", async () => {
		const dir = await makeDir();
		const source = path.join(dir, "source");
		const destination = path.join(dir, "destination");
		await fs.promises.writeFile(source, "token");
		vi.spyOn(fs.promises, "link").mockRejectedValueOnce(fsError("EACCES", "permission denied"));

		await linkOrCopyFile(source, destination);

		expect(await fs.promises.readFile(destination, "utf8")).toBe("token");
	});

	it("keeps an existing destination as a collision when link is denied", async () => {
		const dir = await makeDir();
		const source = path.join(dir, "source");
		const destination = path.join(dir, "destination");
		await fs.promises.writeFile(source, "new");
		await fs.promises.writeFile(destination, "existing");
		vi.spyOn(fs.promises, "link").mockRejectedValueOnce(fsError("EACCES", "permission denied"));

		await expect(linkOrCopyFile(source, destination)).rejects.toMatchObject({ code: "EEXIST" });
		expect(await fs.promises.readFile(destination, "utf8")).toBe("existing");
	});

	it("falls back to a synchronous copy when link is denied", async () => {
		const dir = await makeDir();
		const source = path.join(dir, "source");
		const destination = path.join(dir, "destination");
		await fs.promises.writeFile(source, "sync");
		vi.spyOn(fs, "linkSync").mockImplementationOnce(() => {
			throw fsError("EPERM", "operation not permitted");
		});

		linkOrCopyFileSync(source, destination);

		expect(await fs.promises.readFile(destination, "utf8")).toBe("sync");
	});

	it("moves a file with exclusive-copy publication when link is denied", async () => {
		const dir = await makeDir();
		const source = path.join(dir, "source");
		const destination = path.join(dir, "destination");
		await fs.promises.writeFile(source, "move-me");
		vi.spyOn(fs, "linkSync").mockImplementationOnce(() => {
			throw fsError("EACCES", "permission denied");
		});

		await moveFileAcrossDevices(source, destination);

		expect(fs.existsSync(source)).toBe(false);
		expect(await fs.promises.readFile(destination, "utf8")).toBe("move-me");
		expect((await fs.promises.readdir(dir)).sort()).toEqual(["destination"]);
	});
});
