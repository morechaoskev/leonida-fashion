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
import Cards;
import Panel;
import Photos;

class Main extends Sprite {
	var panel:Panel;
	var card:Card;
	var view:View;
	var fresh = true;

	public function new() {
		super();
		view = new View();
		addChild(view);
		card = new Card();
		addChild(card);
		panel = new Panel();
		addChild(panel);
		visible = false;
		addEventListener(Event.ENTER_FRAME, frame);
	}

	function frame(_:Event) {
		if (!visible) return;
		panel.step();
		card.step();
		view.step();
		Photo.tidy(false);
		// The panel comes in from the left.
		var d = Panel.X - panel.x;
		panel.x = Math.abs(d) < 0.5 ? Panel.X : panel.x + d * 0.3;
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
		card.dock(w / s);
		view.dock(w / s);
		return true;
	}

	/** Shows (1) or hides (0) all of it. */
	@:keep public function wf_show(on:Int):Bool {
		if (on == 1 && !visible) {
			panel.x = Panel.X - 60;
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
	 * the invitation to type ("" on a page that can't be searched).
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
	 * there are, `page` another number for another page. With `photos` 1 the rows are fewer and
	 * higher, and have one more part: the path of a photo, or nothing while there is none.
	 */
	@:keep public function wf_rows(text:String, selected:Int, top:Int, count:Int, page:Int, photos:Int):Bool {
		panel.fill(text, selected, top, count, page, photos == 1);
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
		#if preview
		Preview.start(m);
		#end
	}
}
