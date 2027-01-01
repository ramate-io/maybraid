# Earlier design study for equipping blades

[Download the interactive design](pairing.html) and open the file locally in a browser.
This prototype uses a sample bag and a separate confirmation screen. The [in-game version](../README.md#equipping-tools) puts the two hands directly in the Tools list and confirms each choice in the existing drawer.

![Editing slot 2 and moving Kestrel from slot 1](pairing.png)

## Try moving a blade

Slot 2 starts with Lantern on the left and Regent I on the right. Choose Kestrel from slot 1. The preview shows the new pair and tells you that Skate will remain in slot 1 alone. Choose **Equip** to see both slots together, or **Cancel** to leave both as they were.

Select a slot to edit it again. Try equipping Regent I and Regent II together. Each is an owned copy. The two numerals distinguish copies, independent of rarity or upgrade level.

| Action | Controller | Keyboard | Pointer |
| --- | --- | --- | --- |
| Select a hand | LT or RT | Q or E | Choose the hand |
| Browse | D-pad or left stick | Arrows | Point at a blade |
| Place in selected hand | A | Enter | Choose a blade |
| Clear selected hand | X | X | Clear hand |
| Swap hands | Choose the other hand’s blade | S | Center arrows |
| Equip | Y | Space | Equip |
| Cancel | B | Esc | Cancel |

## Proposed game behavior

- Open **Inventory → Tools** and choose a weapon slot. An equipped blade offers **Edit hands**. Selecting an individual blade for an empty or non-blade slot starts a draft with that blade in the right hand. Keep the ordinary Tools picker available for changing weapon type.
- Show every owned blade once, including either member of an existing pair. Mark its current slot or draft hand. Keep the same bag order while choosing. If a newly filled hand leaves the other empty, focus that empty hand. Either single hand is valid. Clearing both disables Equip. Use the existing slot removal action to empty a slot.
- The hand buttons address the character’s hands. The hilts on the left and right match them. Choosing the opposite hand’s copy exchanges the hands, including when one is empty. With two distinct copies the same design can occupy both hands.
- Only **Equip** moves items. Preview where released blades go and what remains in each source slot. A surviving blade stays in its original hand. Empty source slots close when the weapon queue compacts. Follow the edited slot through compaction. Cancel discards the entire draft, including changes that would have moved other slots.
- A pair travels as one weapon slot during gameplay. Each stick still drives the corresponding hand. The mockup isolates blade choices and uses the same three-slot capacity as Tools.

## Integration boundary

Use the existing inventory picker session to own the destination, selected hand and two optional owned item references. Keep these distinct from the blade design IDs. Capture input through the menu controller while this editor owns focus. Consume the trigger edges here before the existing inventory region toggle. Restore ordinary inventory navigation on exit.

Send one assignment event with both final references. Resolve them against the same bag revision used by the preview. Reject a stale draft or repeated copy before writing anything. Compute the result from the original queue, remove the final references from other slots, and release displaced destination items to the bag. Rebuild the existing lead and partner links once, then refresh the equipment handler and HUD. Preview and commit should share that resolution code. No new combat entity or save format is needed.
