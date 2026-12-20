# Who should use MLX-Serve Tools?

## Value proposition

For creators who make short adverts with MLX-Serve on a Mac, MLX-Serve Tools is a local render queue. Send the shots, voiceover and effects from a chat or terminal, close the client and come back to the files in Finder.

## When to use it

MLX-Serve already generates the media. Its app or bundled script is a good starting point for one take. A batch script also works well when you already know every shot and plan to run the batch in one place.

Use this queue when the work crosses sessions. A job submitted in chat has the same ID in the terminal. You can cancel a waiting shot, inspect the settings of a finished one or keep a synthetic voice for tomorrow’s script. The Mac menu shows what the queue is doing and which models the server has in memory.

The queue only coordinates jobs submitted through these tools. Direct calls from other apps can still compete for the same Mac. The models determine the quality of the performance and picture. The creator decides which takes to keep.

## First release goal

### Goal

Let a creator leave one short advert rendering on their Mac and return to a complete set of takes.

### Why

Even a three-asset cut can involve three different models. A single queue lets the creator spend the interval editing while the Mac changes models between takes.

### Outcome

Start an empty trial with zero of three assets. Submit a video, a spoken line and a sound effect, close the submitting client and reopen the queue. The creator should be able to find and play all three files without resubmitting a job. Count playable files against the three job IDs. This measures delivery. The creator still judges the cut.

### Milestones

1. Recover the same three job IDs in a new session and open their outputs.
2. Revise the line using a saved synthetic reference while keeping the original take intact.

### Owner

The repository maintainer runs the trial. The creator signs off on the result.

Personal voice training, automatic editing and sharing work across Macs are outside this release. The value of this workflow for a wider audience still needs testing.
