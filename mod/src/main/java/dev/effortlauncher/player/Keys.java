package dev.effortlauncher.player;

import java.util.List;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;
import net.minecraftforge.client.event.RegisterKeyMappingsEvent;
import org.lwjgl.glfw.GLFW;

/**
 * Клавиши плеера — в «Управлении» игры, своим разделом. Музыка по умолчанию — на цифровом
 * блоке (игра его не занимает), настройки — на K (в игре свободна). Нажатия разбираются раз
 * в тик ({@link #tick}).
 */
public final class Keys {
    private static final KeyMapping.Category CATEGORY =
        KeyMapping.Category.register(Identifier.fromNamespaceAndPath(EffortPlayer.MODID, "player"));
    /** На сколько меняется громкость за нажатие. */
    private static final float VOLUME_STEP = 0.05f;

    private static final KeyMapping PLAY_PAUSE = key("play_pause", GLFW.GLFW_KEY_KP_5);
    private static final KeyMapping NEXT = key("next", GLFW.GLFW_KEY_KP_6);
    private static final KeyMapping PREVIOUS = key("previous", GLFW.GLFW_KEY_KP_4);
    private static final KeyMapping VOLUME_UP = key("volume_up", GLFW.GLFW_KEY_KP_8);
    private static final KeyMapping VOLUME_DOWN = key("volume_down", GLFW.GLFW_KEY_KP_2);
    private static final KeyMapping TOGGLE = key("toggle", GLFW.GLFW_KEY_KP_0);
    private static final KeyMapping SETTINGS = key("settings", GLFW.GLFW_KEY_K);

    private Keys() {}

    private static KeyMapping key(String name, int glfwKey) {
        return new KeyMapping("key." + EffortPlayer.MODID + "." + name, glfwKey, CATEGORY);
    }

    public static void register(RegisterKeyMappingsEvent event) {
        for (KeyMapping key : List.of(PLAY_PAUSE, NEXT, PREVIOUS, VOLUME_UP, VOLUME_DOWN, TOGGLE, SETTINGS)) {
            event.register(key);
        }
    }

    public static void tick() {
        while (PLAY_PAUSE.consumeClick()) Bridge.playPause();
        while (NEXT.consumeClick()) Bridge.next();
        while (PREVIOUS.consumeClick()) Bridge.previous();
        while (VOLUME_UP.consumeClick()) changeVolume(VOLUME_STEP);
        while (VOLUME_DOWN.consumeClick()) changeVolume(-VOLUME_STEP);
        while (TOGGLE.consumeClick()) {
            PlayerConfig.ENABLED.set(!PlayerConfig.ENABLED.get());
            PlayerConfig.SPEC.save();
        }
        while (SETTINGS.consumeClick()) {
            Minecraft minecraft = Minecraft.getInstance();
            minecraft.gui.setScreen(new SettingsScreen(minecraft.gui.screen()));
        }
    }

    private static void changeVolume(float step) {
        float current = Bridge.volume();
        if (current < 0) return; // громкость системы этой ОС лаунчеру не доступна
        if (Bridge.muted()) Bridge.setMuted(false);
        Bridge.setVolume(current + step);
    }
}
