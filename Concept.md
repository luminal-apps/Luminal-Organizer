# Luminal Organizer: concept

**Naming:** the app is called "Luminal Organizer". "Luminal" is the author's surname and "Luminal Apps" the GitHub
organization, so code, folders and identifiers never use "luminal" alone as the app's name.

Layout draft: [`proto organizer.png`](proto%20organizer.png)

## Original description

> I want you to make an android app in rust, for phones. The idea is to use Photoshop-style interface, because it motivates on productivity. We can use a new open source clean room reimplemintation of photoshop called photocraft. It's repo as well as craft-libs repo is located in /home/work/workspace/Claude/references/. The original app is desktop, but I need an android app. I don't need you to base the organizer on the photocraft code, the reference is to take some code, styles, icons, etc. However, if you think it's a good idea to use craft-libs as dependency, you can. We need discuss it
>
> The UI layout draft is in "proto organizer.png" image. It's inspired by "actions" photoshop panel. But they are tasks. 3 groups "Work", "Life", "Hobby" (we can add more). In them there are statuses "Active", "Ideas", "Backlog" (Ideas not present in the image, but it should be). For now we can't add more statuses. Inside the statuses there are "Layer properties" - they are placeholder items. There should be tasks themselves. For example "Go to english club", "Go to mental cafe", "Dinner", etc. We can add and delete them. The buttons in the buttom row play, record, stop symbols - they move the item from one status to another, Play - to Active, record - to idea, stop - to backlog.
>
> There is navigator panel on top or the main flyout panel. There will be a canvas behind the red rectangle, where the active ideas are represented as rectangles, and we can move them freely. Should be a placeholder for now
>
> There are 3 flyout buttons, should work as vertical tabs. Make only "Actions" for now, the two rest "Info" and "Settings" should contain placeholders for now
>
> If you have questions and ideas, feel free to discuss
>
> Android build tools are in /home/work/workspace/Claude/tools/

## Answers and decisions

**Settings**

> In the settings we will be able to change photoshop color theme and language: english, russian. You can or can not implement these 2 settings in the first shot

**craft-libs: copy icons and styles, write the UI code from scratch?**

> If yes, it's OK

**What do the checkboxes mean?** (suggested: ticked means done; the task stays visible but dimmed)

> Just dimmed/not dimmed. It can have no meaning, I think if it's fully done, I can delete it. If just want to dim in comparasion - so I'm able

**What should `«` do?** (suggested: collapse the panels and show the canvas full screen)

> Should not add it

**What does the far-right toggle button do?** (suggested: hide or show completed tasks)

> Good question. I thought about it, there should be some item preferences window on click. Now implement yet. Maybe change the icon from toggle to "adjusement layer" - the circle with white and black halves

Read as "not implemented yet": the button shows a placeholder for now.

**Which phones?** (suggested: 64-bit ARM, Android 8 or newer)

> I want it to be versatile. So other people can use it. But my phone has Android 13. Idk which CPU

**Should tasks be movable between groups, for example from Work to Life?**

> No

**Dialogs** (after trying version 0.1.1)

> In the modal windows, remove the fake tab style. It shold be of solid color

**History tab**

> Also, add a vertical tab button "history" (the history panel logo from photocraft). It will contain deleted items, like trash bin. But for now it's a placeholder

> Group "Actions" and "History" flyout buttons together, so they appear as tabs, and there is not separator between the buttons

> Make the same for info and settings. Also swap them, so the settings button on top of the info, and the tab is on the left

**Workflow**

> I also want to add: you can do commits and branches. And for testing we should use an emulator

## Proposed by Claude, no objection raised

These were in the same proposal and got no direct answer, so they can still change.

- The folder button adds a group, `+` adds a task to the selected status, and the bin deletes with Undo. Deleting a non-empty group asks first. Double-tap renames.
- Rows are about 44–48 dp tall. All three statuses are always shown, even when empty.
- Tasks are stored in a JSON file in the app's private storage. The app has no network permission.
- Text is typed in a native Android text box, so any keyboard and language works.
