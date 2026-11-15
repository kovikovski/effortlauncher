package dev.effortlauncher.player;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import org.jspecify.annotations.Nullable;

/**
 * «Расположить»: панель и визуализатор (если он отдельно) перетаскиваются мышью прямо по
 * экрану — над миром, если открыто из игры. Возле середины экрана прилипают к ней.
 */
public final class LayoutScreen extends Screen {
    /** На сколько точек от середины экрана элемент к ней прилипает. */
    private static final float SNAP = 4;

    private enum Target { NONE, PANEL, VISUALIZER }

    private final @Nullable Screen parent;
    private Target dragging = Target.NONE;
    private double grabX, grabY;

    public LayoutScreen(@Nullable Screen parent) {
        super(Component.translatable("effortplayer.layout.title"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        int y = this.height / 2 - 10;
        addRenderableWidget(Button.builder(Component.translatable("effortplayer.layout.reset"), button -> reset())
            .bounds(this.width / 2 - 102, y, 100, 20)
            .build());
        addRenderableWidget(Button.builder(CommonComponents.GUI_DONE, button -> onClose())
            .bounds(this.width / 2 + 2, y, 100, 20)
            .build());
    }

    @Override
    public void extractBackground(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float a) {
        // В игре — лёгкое затемнение, чтобы было видно мир и как плеер на нём смотрится.
        if (Minecraft.getInstance().level != null) {
            graphics.fill(0, 0, this.width, this.height, 0x40000000);
        } else {
            super.extractBackground(graphics, mouseX, mouseY, a);
        }
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float a) {
        super.extractRenderState(graphics, mouseX, mouseY, a);
        // Середина экрана — пунктиром: к ней элементы прилипают.
        for (int y = 0; y < this.height; y += 6) {
            graphics.fill(this.width / 2, y, this.width / 2 + 1, y + 3, 0x30FFFFFF);
        }
        graphics.centeredText(this.font, this.title, this.width / 2, this.height / 2 - 40, 0xFFFFFFFF);
        graphics.centeredText(this.font, Component.translatable(PlayerConfig.VIS_ATTACHED.get()
                ? "effortplayer.layout.hintAttached" : "effortplayer.layout.hint"),
            this.width / 2, this.height / 2 - 26, 0xFFAAAAAA);

        graphics.nextStratum();
        Hud.draw(graphics, 1f);
        Hud.Box panel = Hud.panelBox(this.width, this.height);
        if (PlayerConfig.SHOW_VISUALIZER.get() && PlayerConfig.VIS_ATTACHED.get()) {
            // Прилепленный визуализатор едет с панелью — обводим их вместе.
            Hud.Box vis = Hud.visualizerBox(this.width, this.height);
            float top = Math.min(panel.y(), vis.y());
            float bottom = Math.max(panel.y() + panel.height(), vis.y() + vis.height());
            panel = new Hud.Box(panel.x(), top, panel.width(), bottom - top);
        }
        outline(graphics, panel, "effortplayer.layout.panel", hovered(mouseX, mouseY) == Target.PANEL);
        if (PlayerConfig.SHOW_VISUALIZER.get() && !PlayerConfig.VIS_ATTACHED.get()) {
            Hud.Box vis = Hud.visualizerBox(this.width, this.height);
            outline(graphics, vis, "effortplayer.layout.visualizer", hovered(mouseX, mouseY) == Target.VISUALIZER);
        }
    }

    private void outline(GuiGraphicsExtractor graphics, Hud.Box box, String label, boolean active) {
        int color = active || dragging != Target.NONE ? 0xFF000000 | PlayerConfig.accent() : 0x80FFFFFF;
        int x = Math.round(box.x()) - 1, y = Math.round(box.y()) - 1;
        int w = Math.round(box.width()) + 2, h = Math.round(box.height()) + 2;
        graphics.outline(x, y, w, h, color);
        int labelY = y > 12 ? y - 10 : y + h + 2;
        graphics.text(this.font, Component.translatable(label), x, labelY, color, true);
    }

    /** Что под мышью; визуализатор проверяем первым — он может лежать поверх панели. */
    private Target hovered(double x, double y) {
        if (PlayerConfig.SHOW_VISUALIZER.get() && !PlayerConfig.VIS_ATTACHED.get()
            && Hud.visualizerBox(this.width, this.height).contains(x, y)) {
            return Target.VISUALIZER;
        }
        return Hud.panelBox(this.width, this.height).contains(x, y) ? Target.PANEL : Target.NONE;
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (super.mouseClicked(event, doubleClick)) return true;
        dragging = hovered(event.x(), event.y());
        if (dragging == Target.NONE) return false;
        Hud.Box box = box(dragging);
        grabX = event.x() - box.x();
        grabY = event.y() - box.y();
        return true;
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        if (dragging == Target.NONE) return super.mouseDragged(event, dx, dy);
        Hud.Box box = box(dragging);
        float x = (float) (event.x() - grabX), y = (float) (event.y() - grabY);
        // Середина элемента возле середины экрана — ставим ровно по центру.
        if (Math.abs(x + box.width() / 2 - this.width / 2f) < SNAP) x = this.width / 2f - box.width() / 2;
        if (Math.abs(y + box.height() / 2 - this.height / 2f) < SNAP) y = this.height / 2f - box.height() / 2;
        int fx = Hud.fraction(x, this.width, box.width()), fy = Hud.fraction(y, this.height, box.height());
        if (dragging == Target.PANEL) {
            PlayerConfig.PANEL_X.set(fx);
            PlayerConfig.PANEL_Y.set(fy);
        } else {
            PlayerConfig.VIS_X.set(fx);
            PlayerConfig.VIS_Y.set(fy);
        }
        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        dragging = Target.NONE;
        return super.mouseReleased(event);
    }

    private Hud.Box box(Target target) {
        return target == Target.PANEL
            ? Hud.panelBox(this.width, this.height)
            : Hud.visualizerBox(this.width, this.height);
    }

    private void reset() {
        PlayerConfig.PANEL_X.set(1000);
        PlayerConfig.PANEL_Y.set(0);
        PlayerConfig.VIS_X.set(500);
        PlayerConfig.VIS_Y.set(1000);
    }

    @Override
    public void onClose() {
        PlayerConfig.SPEC.save();
        Minecraft.getInstance().gui.setScreen(this.parent);
    }
}
