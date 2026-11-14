package dev.effortlauncher.player;

import java.util.Locale;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractSliderButton;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.CycleButton;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraftforge.common.ForgeConfigSpec;
import org.jspecify.annotations.Nullable;

/**
 * Настройки плеера: две колонки кнопок и ползунков. Всё применяется сразу, а сам плеер
 * рисуется поверх них на своём настоящем месте — видно, что выйдет. Сохраняется на выходе.
 */
public final class SettingsScreen extends Screen {
    private static final int W = 150;
    private static final int H = 20;
    private static final int ROW = 24;

    private final @Nullable Screen parent;

    public SettingsScreen(@Nullable Screen parent) {
        super(Component.translatable("effortplayer.settings.title"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        int left = this.width / 2 - W - 5;
        int right = this.width / 2 + 5;
        int top = 36;

        addRenderableWidget(onOff(left, top, "enabled", PlayerConfig.ENABLED));
        addRenderableWidget(cycle(left, top + ROW, "style", PlayerConfig.STYLE, PlayerConfig.Style.values()));
        addRenderableWidget(cycle(left, top + ROW * 2, "anchor", PlayerConfig.ANCHOR, PlayerConfig.Anchor.values()));
        addRenderableWidget(cycle(left, top + ROW * 3, "autoHide", PlayerConfig.AUTO_HIDE, PlayerConfig.AutoHide.values()));
        addRenderableWidget(onOff(left, top + ROW * 4, "hideInScreens", PlayerConfig.HIDE_IN_SCREENS));
        addRenderableWidget(onOff(left, top + ROW * 5, "launcherAccent", PlayerConfig.LAUNCHER_ACCENT));
        addRenderableWidget(onOff(left, top + ROW * 6, "showCover", PlayerConfig.SHOW_COVER));

        addRenderableWidget(new IntSlider(right, top, "scale", PlayerConfig.SCALE, 50, 200, "%"));
        addRenderableWidget(new IntSlider(right, top + ROW, "opacity", PlayerConfig.OPACITY, 0, 100, "%"));
        addRenderableWidget(new IntSlider(right, top + ROW * 2, "offsetX", PlayerConfig.OFFSET_X, 0, 200, ""));
        addRenderableWidget(new IntSlider(right, top + ROW * 3, "offsetY", PlayerConfig.OFFSET_Y, 0, 200, ""));
        addRenderableWidget(onOff(right, top + ROW * 4, "showProgress", PlayerConfig.SHOW_PROGRESS));
        addRenderableWidget(onOff(right, top + ROW * 5, "showVisualizer", PlayerConfig.SHOW_VISUALIZER));
        addRenderableWidget(new IntSlider(right, top + ROW * 6, "visualizerBars", PlayerConfig.VISUALIZER_BARS, 4, 32, ""));

        addRenderableWidget(Button.builder(CommonComponents.GUI_DONE, button -> onClose())
            .bounds(this.width / 2 - 100, top + ROW * 7 + 14, 200, H)
            .build());
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float a) {
        super.extractRenderState(graphics, mouseX, mouseY, a);
        graphics.centeredText(this.font, this.title, this.width / 2, 14, 0xFFFFFFFF);
        graphics.centeredText(this.font, Component.translatable("effortplayer.settings.keysHint"),
            this.width / 2, 36 + ROW * 7 + 2, 0xFF8C8C8C);
        // Плеер — поверх кнопок, на своём настоящем месте: настраиваешь и сразу видишь.
        graphics.nextStratum();
        Hud.draw(graphics, true);
    }

    @Override
    public void onClose() {
        PlayerConfig.SPEC.save();
        Minecraft.getInstance().gui.setScreen(this.parent);
    }

    private static Component label(String name) {
        return Component.translatable("effortplayer.option." + name);
    }

    private static CycleButton<Boolean> onOff(int x, int y, String name, ForgeConfigSpec.BooleanValue value) {
        return CycleButton.onOffBuilder(value.get())
            .create(x, y, W, H, label(name), (button, on) -> value.set(on));
    }

    private static <E extends Enum<E>> CycleButton<E> cycle(
        int x, int y, String name, ForgeConfigSpec.EnumValue<E> value, E[] options
    ) {
        return CycleButton.<E>builder(
                option -> Component.translatable(
                    "effortplayer.option." + name + "." + option.name().toLowerCase(Locale.ROOT)),
                value.get())
            .withValues(options)
            .create(x, y, W, H, label(name), (button, option) -> value.set(option));
    }

    /** Ползунок целого числа, сразу пишущий в настройку. */
    private static final class IntSlider extends AbstractSliderButton {
        private final String name;
        private final ForgeConfigSpec.IntValue target;
        private final int min;
        private final int max;
        private final String unit;

        IntSlider(int x, int y, String name, ForgeConfigSpec.IntValue target, int min, int max, String unit) {
            super(x, y, W, H, Component.empty(), (Math.min(max, target.get()) - min) / (double) (max - min));
            this.name = name;
            this.target = target;
            this.min = min;
            this.max = max;
            this.unit = unit;
            updateMessage();
        }

        private int current() {
            return min + (int) Math.round(this.value * (max - min));
        }

        @Override
        protected void updateMessage() {
            setMessage(label(name).copy().append(": " + current() + unit));
        }

        @Override
        protected void applyValue() {
            target.set(current());
        }
    }
}
