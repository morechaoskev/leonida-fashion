import flash.display.Graphics;
import flash.display.Shape;
import flash.display.Sprite;
import flash.text.TextFormatAlign;
import Art;
import Flow;
import Photos;
import Txt;

/** The highlighted piece, at the lower right. */
class Card extends Sprite {
	static inline var W = 500.0;
	static inline var H = 218.0;
	static inline var IN = 24.0;
	/** Where the names start, right of the picture. */
	static inline var AT = 118.0;
	/** The upper side of the picture. */
	static inline var TOP = 48.0;
	static inline var MOST_DOTS = 17;

	static var MODES = ["", "PREVIEW", "WEARING", "LOADING", "NOT FOR THIS BODY"];

	var flow:Flow;
	var chip:Shape;
	var state:Word;
	var path:Word;
	var tile:Stamp;
	var photo:Photo;
	var logo:Word;
	var title_:Word;
	var small:Word;
	var style:Word;
	var count:Word;
	var looks:Shape;
	var icon:Word;
	var verdict:Word;
	var goal = 0.0;

	public function new() {
		super();
		dock(1920);
		y = Fit.gap + Fit.h * Fit.zoom - H * Fit.card;
		scaleX = scaleY = Fit.card;
		var s = new Shape();
		addChild(s);
		Paint.glass(s.graphics, 0, 0, W, H, 32);
		flow = new Flow(W, H, 32, 2);
		addChild(flow);
		s = new Shape();
		addChild(s);
		Paint.gloss(s.graphics, 0, 0, W, H, 32);
		chip = new Shape();
		addChild(chip);
		tile = new Stamp(true);
		tile.x = IN;
		tile.y = TOP;
		tile.scaleX = tile.scaleY = 76 / 100;
		addChild(tile);
		photo = new Photo(76);
		photo.x = IN;
		photo.y = TOP;
		addChild(photo);
		looks = new Shape();
		addChild(looks);
		texts();
		visible = false;
	}

	function texts() {
		state = Txt.strong(this, 12, TextFormatAlign.CENTER);
		path = Txt.text(this, 15, TextFormatAlign.RIGHT);
		logo = Txt.logo(this);
		title_ = Txt.strong(this, 25, TextFormatAlign.LEFT);
		small = Txt.strong(this, 20, TextFormatAlign.LEFT);
		style = Txt.text(this, 17, TextFormatAlign.LEFT);
		count = Txt.text(this, 14, TextFormatAlign.RIGHT);
		icon = Txt.icon(this, 18);
		verdict = Txt.lines(this, 15, 72);
	}

	public function dock(right:Float) {
		x = right - Fit.left - W * Fit.card;
	}

	/** See `Main.wf_card`. */
	public function show(title:String, where:String, styleName:String, at:Int, of:Int, fit:String, tone:Int, mode:Int) {
		goal = title == null || title == "" ? 0 : 1;
		if (goal == 0) return photo.show("");
		var f = where.split("\t"), used = IN + stateChip(mode) + 14, picture = f.length > 1 ? f[1] : "", tints = f.length > 2 ? f[2] : "";
		Txt.fit(path, used, 16, W - IN - used, f[0], Paint.MUTED);
		tile.show(picture);
		photo.show(f.length > 3 ? f[3] : "");
		named(title, styleName, picture);
		looks.graphics.clear();
		if (of > 1) colors(tints, at, of);
		count.visible = of > 1;
		said(fit, tone, of > 1 ? 164 : 141);
	}

	public function empty() {
		photo.show("");
	}

	/** The name, under the brand's if it has one. */
	function named(title:String, styleName:String, picture:String) {
		var sign = picture.indexOf("@"), brand = sign >= 0, x = picture == "" ? IN : AT, w = W - IN - x;
		logo.visible = brand;
		if (brand) Brand.write(logo, picture.substr(sign), x + 1, TOP + 13, w, 0.92, Paint.TEXT, false);
		var y = brand ? TOP + 28 : TOP + 8;
		Txt.put(title_, x - 2, y, W, title, Paint.TEXT);
		var long = title_.textWidth > w;
		title_.visible = !long;
		title_.room = w + 4;
		small.visible = long;
		if (long) Txt.fit(small, x - 2, y + 3, w + 4, title, Paint.TEXT);
		Txt.fit(style, x - 1, y + 34, w, styleName, Paint.SOFT);
	}

	/** Says what the card is about; returns how wide that is. */
	function stateChip(mode:Int):Float {
		var g = chip.graphics;
		g.clear();
		state.visible = mode != 0;
		if (mode == 0) return 0;
		Txt.put(state, IN, 17, 240, MODES[mode], mode == 2 ? Paint.INK : (mode == 4 ? Paint.GOLD : Paint.TEXT));
		var w = state.textWidth + 24;
		state.room = w;
		if (mode == 1) preview(g, w);
		if (mode == 2) Paint.blend(g, IN, 14, w, 26, 13, Paint.clear ? 0xFFFFFF : 0x9CFFD0, 1, Paint.clear ? 0xE2E3EA : 0x38D094, 1, true);
		if (mode < 3) Paint.rim(g, IN, 14, w, 26, 13, 1, 0.7, 0.15, 0.2);
		if (mode > 2) Paint.edge(g, IN, 14, w, 26, 13, 1.4, mode == 4 ? Paint.GOLD : Paint.SOFT, 0.8);
		return w;
	}

	static function preview(g:Graphics, w:Float) {
		if (Paint.clear) Paint.drop(g, IN, 14, w, 26, 13) else Paint.dawn(g, IN, 14, w, 26, 13, 1, false);
	}

	/** The colors it comes in, the current one with a ring; a bar if there are too many or none are known. */
	function colors(tints:String, at:Int, of:Int) {
		Txt.put(count, W - IN - 120, 137, 120, at + " of " + of, Paint.MUTED);
		if (of > MOST_DOTS || tints.length != of) return progress(at, of);
		for (i in 0...of) dot(looks.graphics, IN + 12 + i * 22, 147, Art.TINTS.indexOf(tints.charAt(i)), i == at - 1);
	}

	static function dot(g:Graphics, x:Float, y:Float, tint:Int, on:Bool) {
		if (on) Paint.edge(g, x - 11.5, y - 11.5, 23, 23, 11.5, 2, 0xFFFFFF, 0.95);
		if (tint < 0) return Paint.edge(g, x - 7.5, y - 7.5, 15, 15, 7.5, 1.5, Paint.MUTED, 0.9);
		Paint.blend(g, x - 7.5, y - 7.5, 15, 15, 7.5, Paint.mix(Art.COLORS[tint], 0xFFFFFF, 0.22), 1, Art.COLORS[tint], 1, true);
		Paint.edge(g, x - 7.5, y - 7.5, 15, 15, 7.5, 1, 0xFFFFFF, 0.35);
	}

	function progress(at:Int, of:Int) {
		var g = looks.graphics, w = W - 2 * IN - 90, part = Math.max(18, w / of);
		Paint.box(g, IN, 144, w, 6, 3, 0xFFFFFF, 0.12);
		Paint.dawn(g, IN + (w - part) * (at - 1) / (of - 1), 144, part, 6, 3, 1, false);
	}

	/** How it goes with the rest; `tone` 1: well, 2: maybe not, else just so. */
	function said(fit:String, tone:Int, y:Float) {
		var has = fit != null && fit != "";
		icon.visible = verdict.visible = has;
		if (!has) return;
		var color = tone == 1 ? Paint.MINT : (tone == 2 ? Paint.GOLD : Paint.SOFT);
		Txt.put(icon, IN - 5, y + 0.5, 30, tone == 1 ? "o" : (tone == 2 ? "f" : "g"), color);
		Txt.put(verdict, IN + 27, y, W - 2 * IN - 24, fit, color);
	}

	public function step() {
		var d = goal - alpha;
		alpha = Math.abs(d) < 0.04 ? goal : alpha + d * 0.3;
		visible = alpha > 0.02;
		if (Flow.clock % 2 == 0) flow.step();
	}
}

/** What the camera shows, at the upper right: like the screen of a camcorder. */
class View extends Sprite {
	static inline var W = 420.0;
	static inline var H = 124.0;

	var flow:Flow;
	var heading:Word;
	var hint:Word;
	var lamp:Shape;
	var tick = 0;

	public function new() {
		super();
		dock(1920);
		y = Fit.gap;
		scaleX = scaleY = Fit.card;
		var s = new Shape();
		addChild(s);
		Paint.glass(s.graphics, 0, 0, W, H, 28);
		flow = new Flow(W, H, 28, 1);
		addChild(flow);
		s = new Shape();
		addChild(s);
		Paint.gloss(s.graphics, 0, 0, W, H, 28);
		var tile = new Stamp(false);
		tile.x = 26;
		tile.y = 22;
		addChild(tile);
		tile.show("camcorder:0");
		heading = Txt.strong(this, 18, TextFormatAlign.LEFT);
		hint = Txt.lines(this, 15, 44);
		var on = Txt.strong(this, 12, TextFormatAlign.RIGHT);
		Txt.put(on, W - 92, 30.5, 50, "LIVE", Paint.TEXT);
		lamp = new Shape();
		addChild(lamp);
		Paint.dot(lamp.graphics, W - 32, 40, 5, Paint.clear ? 0xFFFFFF : 0xFF4D6D);
		visible = false;
	}

	public function dock(right:Float) {
		x = right - Fit.left - W * Fit.card;
	}

	public function show(what:String, how:String) {
		visible = what != null && what != "";
		if (!visible) return;
		Txt.fit(heading, 72, 27, W - 172, what, Paint.TEXT);
		Txt.put(hint, 26, 63, W - 44, how, Paint.MUTED);
	}

	public function step() {
		tick = (tick + 1) % 60;
		lamp.alpha = tick < 40 ? 1 : 0.25;
		if (Flow.clock % 2 == 1) flow.step();
	}
}
