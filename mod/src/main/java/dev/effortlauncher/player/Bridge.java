package dev.effortlauncher.player;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.awt.image.BufferedImage;
import java.io.BufferedReader;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import javax.imageio.ImageIO;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import com.mojang.logging.LogUtils;

/**
 * Связь с лаунчером (src-tauri/src/bridge.rs в репозитории effortlauncher).
 *
 * <p>Лаунчер передаёт игре порт и токен свойствами Java. Мод подключается к 127.0.0.1,
 * первой строкой шлёт токен и дальше читает строки JSON: что играет ({@code state}),
 * обложку ({@code art}), полоски визуализатора ({@code bars}). Обратно — команды
 * ({@link #send}). Всё чтение — в своём потоке; рисующий поток только берёт готовое из
 * volatile-полей и ничего не ждёт.
 *
 * <p>Игра запущена не из effortlauncher — свойств нет, мост не включается, плеер молчит.
 */
public final class Bridge {
    private static final Logger LOG = LogUtils.getLogger();
    /** Версия протокола, которую мод понимает (лаунчер шлёт свою в hello). */
    private static final int PROTOCOL = 1;
    /** Лаунчер пропал (закрыли окно) — пробуем снова через столько. */
    private static final long RETRY_MS = 3000;
    /** Обложку храним маленькой: на экране она 32–64 точки. */
    private static final int ART_SIZE = 64;

    /** Что играет; {@code null} — ничего. */
    public record NowPlaying(
        String player,
        String title,
        String artist,
        boolean playing,
        long positionMs,
        long lengthMs,
        /** Когда пришло — для плавного прогресса между сообщениями (System.nanoTime). */
        long receivedAt
    ) {
        /** Позиция сейчас: пока играет, время идёт и без новых сообщений. */
        public long positionNow() {
            if (positionMs < 0) return -1;
            long elapsed = playing ? (System.nanoTime() - receivedAt) / 1_000_000 : 0;
            long now = positionMs + elapsed;
            return lengthMs > 0 ? Math.min(now, lengthMs) : now;
        }
    }

    /** Обложка, уже разобранная: ART_SIZE×ART_SIZE пикселей ARGB. */
    public record Art(String key, int[] argb) {}

    private static volatile boolean connected;
    private static volatile @Nullable NowPlaying nowPlaying;
    private static volatile float volume = -1;
    private static volatile boolean muted;
    private static volatile @Nullable Art art;
    /** Уровни 0–100: сначала левый канал, потом правый. */
    private static volatile int[] bars = new int[0];
    private static volatile @Nullable OutputStream out;
    /** Сколько полосок визуализатора на канал просили последним (0 — не нужен). */
    private static int requestedBars = -1;

    private Bridge() {}

    /** Запускает связь, если игра запущена из effortlauncher. */
    public static void start() {
        String port = System.getProperty("effortlauncher.bridge.port");
        String token = System.getProperty("effortlauncher.bridge.token");
        if (port == null || token == null) {
            LOG.info("effortlauncher player: игра запущена не из effortlauncher — плеер выключен");
            return;
        }
        Thread thread = new Thread(() -> run(Integer.parseInt(port), token), "effortplayer-bridge");
        thread.setDaemon(true);
        thread.start();
    }

    public static boolean connected() {
        return connected;
    }

    public static @Nullable NowPlaying nowPlaying() {
        return nowPlaying;
    }

    /** 0–1; меньше нуля — громкость системы неизвестна. */
    public static float volume() {
        return volume;
    }

    public static boolean muted() {
        return muted;
    }

    public static @Nullable Art art() {
        return art;
    }

    public static int[] bars() {
        if (FAKE_BARS && requestedBars > 0) return fakeBars(requestedBars);
        return bars;
    }

    /** Для снимков без звука (smoke-тест лаунчера): ровный «музыкальный» спектр, который дышит. */
    private static final boolean FAKE_BARS = Boolean.getBoolean("effortplayer.debug.fakeBars");

    private static int[] fakeBars(int perChannel) {
        double t = System.nanoTime() / 1e9;
        int[] out = new int[perChannel * 2];
        for (int channel = 0; channel < 2; channel++) {
            for (int i = 0; i < perChannel; i++) {
                double f = i / (double) perChannel;
                double level = 0.85 * Math.exp(-2.2 * f) + 0.25 * Math.sin(f * 9 + t * 3 + channel) * Math.exp(-f);
                level *= 0.75 + 0.25 * Math.sin(t * 5 + i * 0.7);
                out[channel * perChannel + i] = (int) Math.round(Math.max(0.03, Math.min(1, level)) * 100);
            }
        }
        return out;
    }

    // --- Команды лаунчеру ---

    public static void playPause() {
        control("playPause");
    }

    public static void next() {
        control("next");
    }

    public static void previous() {
        control("previous");
    }

    public static void setVolume(float level) {
        JsonObject command = command("volume");
        command.addProperty("level", Math.max(0, Math.min(1, level)));
        send(command);
        volume = level;
    }

    public static void setMuted(boolean value) {
        JsonObject command = command("mute");
        command.addProperty("muted", value);
        send(command);
        muted = value;
    }

    /** Сколько полосок на канал нужно (0 — визуализатор не нужен). Повтор не шлётся. */
    public static synchronized void wantBars(int perChannel) {
        if (perChannel == requestedBars || !connected) return;
        requestedBars = perChannel;
        JsonObject command = command("visualizer");
        command.addProperty("bars", perChannel);
        send(command);
        if (perChannel == 0) bars = new int[0];
    }

    private static void control(String name) {
        JsonObject command = command("control");
        command.addProperty("control", name);
        send(command);
    }

    private static JsonObject command(String type) {
        JsonObject command = new JsonObject();
        command.addProperty("type", type);
        return command;
    }

    private static void send(JsonObject command) {
        OutputStream stream = out;
        if (stream == null) return;
        byte[] line = (command + "\n").getBytes(StandardCharsets.UTF_8);
        synchronized (Bridge.class) {
            try {
                stream.write(line);
                stream.flush();
            } catch (IOException err) {
                LOG.debug("effortlauncher player: команда не ушла: {}", err.toString());
            }
        }
    }

    // --- Чтение ---

    private static void run(int port, String token) {
        LOG.info("effortlauncher player: подключаюсь к лаунчеру, порт {}", port);
        boolean reported = false;
        while (true) {
            // Именно 127.0.0.1: лаунчер слушает IPv4, а getLoopbackAddress() при
            // -Djava.net.preferIPv6Addresses=system (так запускают игру) отдаёт ::1.
            try (Socket socket = new Socket(InetAddress.getByAddress(new byte[] {127, 0, 0, 1}), port)) {
                socket.setTcpNoDelay(true);
                OutputStream stream = socket.getOutputStream();
                stream.write((token + "\n").getBytes(StandardCharsets.UTF_8));
                stream.flush();
                out = stream;
                BufferedReader reader = new BufferedReader(
                    new InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8));
                String line;
                while ((line = reader.readLine()) != null) {
                    handle(line);
                }
            } catch (IOException err) {
                // Первую ошибку — в лог (почему плеер молчит), дальше не засоряем.
                if (!reported) {
                    LOG.info("effortlauncher player: нет связи с лаунчером: {}", err.toString());
                    reported = true;
                }
            } catch (RuntimeException err) {
                LOG.warn("effortlauncher player: непонятный ответ лаунчера", err);
            }
            disconnected();
            try {
                Thread.sleep(RETRY_MS);
            } catch (InterruptedException err) {
                return;
            }
        }
    }

    private static void disconnected() {
        out = null;
        connected = false;
        nowPlaying = null;
        bars = new int[0];
        synchronized (Bridge.class) {
            requestedBars = -1;
        }
    }

    private static void handle(String line) {
        JsonObject message = JsonParser.parseString(line).getAsJsonObject();
        switch (message.get("type").getAsString()) {
            case "hello" -> {
                int protocol = message.get("protocol").getAsInt();
                if (protocol != PROTOCOL) {
                    LOG.warn("effortlauncher player: протокол лаунчера {}, мод знает {}", protocol, PROTOCOL);
                }
                if (!connected) {
                    LOG.info("effortlauncher player: связь с лаунчером есть (протокол {})", protocol);
                }
                connected = true;
            }
            case "state" -> readState(message);
            case "art" -> readArt(message);
            case "bars" -> {
                JsonArray levels = message.getAsJsonArray("levels");
                int[] next = new int[levels.size()];
                for (int i = 0; i < next.length; i++) next[i] = levels.get(i).getAsInt();
                bars = next;
            }
            default -> {} // новое сообщение из лаунчера новее мода — пропускаем
        }
    }

    private static void readState(JsonObject message) {
        JsonElement playing = message.get("nowPlaying");
        if (playing == null || playing.isJsonNull()) {
            nowPlaying = null;
        } else {
            JsonObject p = playing.getAsJsonObject();
            nowPlaying = new NowPlaying(
                string(p, "player"),
                string(p, "title"),
                string(p, "artist"),
                p.get("playing").getAsBoolean(),
                number(p, "positionMs"),
                number(p, "lengthMs"),
                System.nanoTime());
        }
        JsonElement level = message.get("volume");
        if (level != null && level.isJsonObject()) {
            volume = level.getAsJsonObject().get("level").getAsFloat();
            muted = level.getAsJsonObject().get("muted").getAsBoolean();
        } else {
            volume = -1;
        }
    }

    /** Обложка приходит как есть (PNG, JPEG…): разбираем здесь, не в рисующем потоке. */
    private static void readArt(JsonObject message) {
        JsonElement data = message.get("data");
        JsonElement key = message.get("key");
        if (data == null || data.isJsonNull() || key == null || key.isJsonNull()) {
            art = null;
            return;
        }
        try {
            byte[] bytes = Base64.getDecoder().decode(data.getAsString());
            BufferedImage image = ImageIO.read(new ByteArrayInputStream(bytes));
            art = image == null ? null : new Art(key.getAsString(), square(image));
        } catch (IOException | IllegalArgumentException err) {
            art = null;
        }
    }

    /** Центральный квадрат картинки, ужатый до ART_SIZE (сглаживание — усреднением). */
    private static int[] square(BufferedImage image) {
        int side = Math.min(image.getWidth(), image.getHeight());
        int left = (image.getWidth() - side) / 2;
        int top = (image.getHeight() - side) / 2;
        int[] result = new int[ART_SIZE * ART_SIZE];
        for (int y = 0; y < ART_SIZE; y++) {
            for (int x = 0; x < ART_SIZE; x++) {
                int x0 = left + x * side / ART_SIZE, x1 = Math.max(x0 + 1, left + (x + 1) * side / ART_SIZE);
                int y0 = top + y * side / ART_SIZE, y1 = Math.max(y0 + 1, top + (y + 1) * side / ART_SIZE);
                long r = 0, g = 0, b = 0, n = 0;
                for (int sy = y0; sy < y1; sy++) {
                    for (int sx = x0; sx < x1; sx++) {
                        int c = image.getRGB(sx, sy);
                        r += (c >> 16) & 0xFF;
                        g += (c >> 8) & 0xFF;
                        b += c & 0xFF;
                        n++;
                    }
                }
                result[y * ART_SIZE + x] = 0xFF000000 | (int) (r / n) << 16 | (int) (g / n) << 8 | (int) (b / n);
            }
        }
        return result;
    }

    public static int artSize() {
        return ART_SIZE;
    }

    private static String string(JsonObject object, String name) {
        JsonElement value = object.get(name);
        return value == null || value.isJsonNull() ? "" : value.getAsString();
    }

    private static long number(JsonObject object, String name) {
        JsonElement value = object.get(name);
        return value == null || value.isJsonNull() ? -1 : value.getAsLong();
    }
}
