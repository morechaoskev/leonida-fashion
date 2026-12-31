// The screen of Leonida Fashion: the panel with the tabs and the list on the left, the card of the
// highlighted piece at the lower right and what the camera shows at the upper right. The mod calls
// the `wf_...` functions of the root; the game draws the movie by itself.
//
// Build: ./build.sh. Built the way of VIper's own menu movie (GPL-3.0-or-later), and with only what
// that one uses: the game's movie player refuses large methods and ends the game over some calls
// (reading `defaultTextFormat`, for one). So: small methods, no filters, no blend modes, and only
// the kind of images VIper's movie shows, loaded the way it does.
// What never changes is drawn once, and a row is only drawn again if it changed.

import flash.display.Sprite;
import flash.events.Event;
import Art;
import Cards;
import Flow;
import Panel;
import Photos;

class Main extends Sprite {
	var panel:Panel;
	var card:Card;
	var view:View;
	var fresh = true;
	/** What `wf_look` was told last: in colors, moving and large at first. */
	var worn = 1610;

	/** How wide the screen is, in the pixels of this movie. */
	var wide = 1920.0;

	public function new() {
		super();
		Paint.wear(false, 0);
		build();
		visible = false;
		addEventListener(Event.ENTER_FRAME, frame);
	}

	function build() {
		view = new View();
		addChild(view);
		card = new Card();
		addChild(card);
		panel = new Panel();
		addChild(panel);
	}

	/**
	 * The look: 0 in colors, 1 clear glass; whether the lava moves in the glass (1) or not (0); a small (0),
	 * medium (1) or large (2) menu; and how clear (-100) or dark (100) the glass is.
	 * It starts from nothing: the mod sends all of it again.
	 */
	@:keep public function wf_look(look:Int, move:Int, size:Int, tint:Int):Bool {
		var all = look + 2 * move + 4 * size + 16 * (tint + 100);
		if (all == worn) return true;
		worn = all;
		panel.empty();
		card.empty();
		Photo.tidy(true);
		while (numChildren > 0) removeChildAt(0);
		Stamp.forget();
		Flow.on = move == 1;
		Fit.take(size);
		Paint.wear(look == 1, tint);
		build();
		card.dock(wide);
		view.dock(wide);
		if (visible) panel.begin();
		fresh = true;
		return true;
	}

	function frame(_:Event) {
		if (!visible) return;
		Flow.clock++;
		panel.step();
		card.step();
		view.step();
		Photo.tidy(false);
		// The panel comes in from the left.
		var d = Fit.left - panel.x;
		panel.x = Math.abs(d) < 0.5 ? Fit.left : panel.x + d * 0.3;
		panel.alpha = Math.min(1, panel.alpha + 0.14);
	}

	/**
	 * How big the game's screen is in its own pixels, often 3840 x 2160. This one is made for
	 * 1920 x 1080 and grows with it; on a wider screen the card and the view stay at the right.
	 */
	@:keep public function wf_size(w:Float, h:Float):Bool {
		var s = Math.min(w / 1920, h / 1080);
		if (!(s > 0)) return false;
		scaleX = scaleY = s;
		y = (h - 1080 * s) / 2;
		wide = w / s;
		card.dock(wide);
		view.dock(wide);
		return true;
	}

	/** Shows (1) or hides (0) all of it. */
	@:keep public function wf_show(on:Int):Bool {
		if (on == 1 && !visible) {
			panel.x = Fit.left - 60;
			panel.alpha = 0;
			panel.begin();
			card.alpha = 0;
			fresh = true;
		}
		visible = on == 1;
		if (!visible) {
			panel.empty();
			card.empty();
			Photo.tidy(true);
		}
		return true;
	}

	/** The key that opens and closes the menu, for beside the name of the mod. */
	@:keep public function wf_key(name:String):Bool {
		panel.key(name);
		return true;
	}

	/**
	 * The top of the panel: which tab (from 0), where in it, "3 / 25", the text of the search, and
	 * the invitation to type ("" on a page that can't be searched), behind a tab with the key for it.
	 */
	@:keep public function wf_head(tab:Int, path:String, count:String, text:String, hint:String):Bool {
		panel.head(tab, path, count, text, hint, fresh);
		fresh = false;
		return true;
	}

	/**
	 * The rows on the screen, one per line: `kind \t icon \t label \t detail \t mark`. Kinds: `a`
	 * does something, `s` opens a page, `v` a choice, `0` and `1` off and on, `m` only says something.
	 * Icon: see `Art.button`, or nothing. A label of `@` and a number is the name of that brand, the
	 * way it writes itself. Mark: `1` worn, `2` loading, `0` neither.
	 * `selected` is the highlighted one of them, `top` how many come before them, `count` how many
	 * there are, `page` another number for another page. With `icons` 1 they are icons side by side, like
	 * the apps of a phone, and have one more part: the path of a photo, or nothing while there is none.
	 * Mark `n5` is a 5 on the corner of the icon.
	 */
	@:keep public function wf_rows(text:String, selected:Int, top:Int, count:Int, page:Int, icons:Int):Bool {
		panel.fill(text, selected, top, count, page, icons == 1);
		return true;
	}

	/** The text about the highlighted row, and the keys: lines of `key \t what it does \t ...`. */
	@:keep public function wf_foot(about:String, keys:String):Bool {
		panel.foot(about, keys);
		return true;
	}

	/**
	 * The card: name ("" for no card), `category \t icon \t a letter for the color of every look \t photo`,
	 * name of the look, which one of how many, how it goes with the rest (`tone` 1 well, 2 maybe
	 * not, 0 neither), and `mode` 1 preview, 2 worn, 3 loading, 4 not for this body.
	 */
	@:keep public function wf_card(title:String, where:String, look:String, at:Int, of:Int, fit:String, tone:Int, mode:Int):Bool {
		card.show(title, where, look, at, of, fit, tone, mode);
		return true;
	}

	/** The letters for typing with a controller, and which of them is chosen, from 0; -1 for none. Comes before the rows. */
	@:keep public function wf_board(at:Int):Bool {
		panel.board(at);
		return true;
	}

	/** What the camera shows and how to move it; "" for nothing. */
	@:keep public function wf_view(what:String, how:String):Bool {
		view.show(what, how);
		return true;
	}
}

class Wardrobe {
	static function main() {
		Txt.register();
		var m = new Main();
		flash.Lib.current.addChild(m);
		var root:Dynamic = flash.Lib.current;
		root.wf_size = m.wf_size;
		root.wf_show = m.wf_show;
		root.wf_key = m.wf_key;
		root.wf_head = m.wf_head;
		root.wf_rows = m.wf_rows;
		root.wf_foot = m.wf_foot;
		root.wf_card = m.wf_card;
		root.wf_view = m.wf_view;
		root.wf_look = m.wf_look;
		root.wf_board = m.wf_board;
	}
}
