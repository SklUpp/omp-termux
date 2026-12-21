/**
 * Android helper behaviour at the process boundary. Notification tests mock
 * `Bun.spawn`, so running the suite on a Termux device never posts a real card.
 */
import { afterEach, describe, expect, it, vi } from "bun:test";
import * as fs from "node:fs/promises";
import {
	acquireWakeLock,
	adjustOomScoreAdj,
	androidNotificationId,
	clearAndroidNotification,
	flushAndroidWakeLock,
	newAndroidAskNotificationId,
	releaseWakeLock,
	retainAndroidWakeLock,
	sendAndroidNotification,
} from "../src/utils/android-helpers";

const originalTermuxVersion = process.env.TERMUX_VERSION;
const originalPiNotifications = process.env.PI_NOTIFICATIONS;

afterEach(async () => {
	await flushAndroidWakeLock();
	vi.restoreAllMocks();
	restoreEnv("TERMUX_VERSION", originalTermuxVersion);
	restoreEnv("PI_NOTIFICATIONS", originalPiNotifications);
});

function restoreEnv(key: string, value: string | undefined): void {
	if (value === undefined) {
		delete process.env[key];
	} else {
		process.env[key] = value;
	}
}

function mockSpawn(result: { code?: number; stderr?: string } = {}): string[][] {
	process.env.TERMUX_VERSION = "0.118";
	const calls: string[][] = [];
	vi.spyOn(Bun, "spawn").mockImplementation(((cmd: string[]) => {
		calls.push(cmd);
		return {
			stderr: new ReadableStream({
				start(controller) {
					if (result.stderr) controller.enqueue(new TextEncoder().encode(result.stderr));
					controller.close();
				},
			}),
			kill: () => {},
			exited: Promise.resolve(result.code ?? 0),
		} as never;
	}) as unknown as typeof Bun.spawn);
	return calls;
}

describe("android helpers: notifications", () => {
	it("posts the fixed status text, addressed to the process status id", async () => {
		const calls = mockSpawn();

		const outcome = await sendAndroidNotification("omp", "Complete");

		expect(outcome).toEqual({ ok: true });
		expect(calls).toEqual([
			["termux-notification", "--id", androidNotificationId(), "--title", "omp", "--content", "Complete"],
		]);
	});

	it("uses a distinct per-prompt id that cannot collide with the status card", async () => {
		const calls = mockSpawn();
		const first = newAndroidAskNotificationId();
		const second = newAndroidAskNotificationId();

		await sendAndroidNotification("omp", "Waiting for input", { id: first });
		await sendAndroidNotification("omp", "Waiting for input", { id: second });

		expect(first).not.toBe(second);
		expect(first).not.toBe(androidNotificationId());
		expect(first.startsWith(`omp-ask-${process.pid}-`)).toBe(true);
		expect(calls.map(args => args[2])).toEqual([first, second]);
	});

	it("removes exactly the id it is given, even when notifications are muted", async () => {
		const calls = mockSpawn();
		process.env.PI_NOTIFICATIONS = "off";

		await clearAndroidNotification("omp-ask-1-7");

		expect(calls).toEqual([["termux-notification-remove", "omp-ask-1-7"]]);
	});

	it("does not spawn when PI_NOTIFICATIONS suppresses notifications", async () => {
		const calls = mockSpawn();
		process.env.PI_NOTIFICATIONS = "off";

		const outcome = await sendAndroidNotification("omp", "Complete");

		expect(calls).toHaveLength(0);
		expect(outcome).toEqual({ ok: false, error: "notifications suppressed" });
	});

	it("bounds the reported failure message and never adds raw argv", async () => {
		mockSpawn({ code: 1, stderr: "x".repeat(2000) });

		const outcome = await sendAndroidNotification("omp", "Complete");

		expect(outcome.ok).toBe(false);
		expect(outcome.error?.length).toBeLessThanOrEqual(512);
		expect(outcome.error).not.toContain("--id");
	});

	it("reports unavailability outside Termux without spawning", async () => {
		const calls = mockSpawn();
		delete process.env.TERMUX_VERSION;
		if (process.platform === "android") return; // A real device always reports android.

		const outcome = await sendAndroidNotification("omp", "Complete");

		expect(calls).toHaveLength(0);
		expect(outcome).toEqual({ ok: false, error: "notification unavailable on this platform" });
	});

	it("clamps and truncates text before spawning", async () => {
		const calls = mockSpawn();

		await sendAndroidNotification("t".repeat(400), "b".repeat(900));

		expect(calls[0]).toContain("t".repeat(200));
		expect(calls[0]).toContain("b".repeat(500));
	});
});

describe("android helpers: wake-lock and OOM", () => {
	it("reports the real wake-lock command outcome without spawning a real helper when mocked", async () => {
		const calls = mockSpawn({ code: 1, stderr: "command missing" });
		const res = await acquireWakeLock();
		expect(res).toEqual({ ok: false, error: "command missing" });
		expect(calls).toEqual([["termux-wake-lock"]]);
	});

	it("reports the real release command outcome", async () => {
		const calls = mockSpawn();
		const res = await releaseWakeLock();
		expect(res).toEqual({ ok: true });
		expect(calls).toEqual([["termux-wake-unlock"]]);
	});

	it("reports code-less Permission denied OOM failure accurately", async () => {
		vi.spyOn(fs, "writeFile").mockRejectedValue(new Error("Permission denied"));
		const res = await adjustOomScoreAdj(-500);
		expect(res.ok).toBe(false);
		expect(res.error).toContain("OOM adjust denied");
	});

	it("OOM adjust reports denial accurately and does not claim success", async () => {
		vi.spyOn(fs, "writeFile").mockRejectedValue(
			Object.assign(new Error("EACCES: permission denied"), { code: "EACCES" }),
		);
		const res = await adjustOomScoreAdj(-500);
		expect(res.ok).toBe(false);
		expect(res.error).toContain("OOM adjust denied");
		expect(res.error).not.toContain("ghp_");
	});

	it("clamps OOM score before writing and confirms via read-back", async () => {
		const write = vi.spyOn(fs, "writeFile").mockResolvedValue();
		vi.spyOn(fs, "readFile").mockResolvedValue("-1000" as never);
		const res = await adjustOomScoreAdj(-5000);
		expect(res).toEqual({ ok: true });
		expect(write).toHaveBeenCalledWith("/proc/self/oom_score_adj", "-1000");
	});

	it("coalesces concurrent retainAndroidWakeLock holders and releases after idle grace", async () => {
		vi.useFakeTimers();
		try {
			const calls = mockSpawn();
			const releaseA = retainAndroidWakeLock();
			const releaseB = retainAndroidWakeLock();
			expect(calls).toEqual([["termux-wake-lock"]]);

			releaseA();
			vi.advanceTimersByTime(2100);
			await Promise.resolve();
			expect(calls).toEqual([["termux-wake-lock"]]);

			releaseB();
			vi.advanceTimersByTime(2100);
			await Promise.resolve();
			await Promise.resolve();
			expect(calls).toEqual([["termux-wake-lock"], ["termux-wake-unlock"]]);
		} finally {
			vi.useRealTimers();
		}
	});

	it("reports the real release command failure outcome", async () => {
		const calls = mockSpawn({ code: 1, stderr: "unlock failed" });
		const res = await releaseWakeLock();
		expect(res).toEqual({ ok: false, error: "unlock failed" });
		expect(calls).toEqual([["termux-wake-unlock"]]);
	});
});
