import haxe.macro.Context;
import haxe.macro.Expr;

/** Gives the movie's root (Haxe's boot clip) the functions the mod calls. */
class WardrobeBuild {
	public static macro function rootFields():Array<Field> {
		var fields = Context.getBuildFields();
		for (name in ["wf_key", "wf_head", "wf_rows", "wf_foot", "wf_card", "wf_view", "wf_show", "wf_size", "wf_look", "wf_board"])
			fields.push({name: name, access: [APublic], kind: FVar(macro :Dynamic), pos: Context.currentPos()});
		return fields;
	}
}
