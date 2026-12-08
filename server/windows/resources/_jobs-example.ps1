# OdysseyVI 1.1.3B65 example resource: state bags and scripts' own events.
# A tiny "job" system: /job police puts a bag on the player; every client around them can read it
# (and draw a HUD from it, when the trainer's script page is in). /job with no name clears it.
# To turn this on, take the _ off its name and restart the server. See README.txt.
try {
    [Console]::InputEncoding = New-Object System.Text.UTF8Encoding $false
    [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
} catch {}

function Send($what) {
    [Console]::Out.WriteLine(($what | ConvertTo-Json -Compress))
    [Console]::Out.Flush()
}

Send @{ 'do' = 'command'; name = 'job' }

$jobs = @{}

while ($null -ne ($line = [Console]::In.ReadLine())) {
    try { $e = $line | ConvertFrom-Json } catch { continue }

    if ($e.event -eq 'command' -and $e.command -eq 'job') {
        $name = ($e.args | ForEach-Object { "$_".Trim() } | Select-Object -First 1)
        if ($name) {
            $jobs[[string]$e.id] = $name
            # The bag goes on the player: the server keeps it, passes it to the others, and gives it to
            # anyone who joins later. Clear it with an empty value.
            Send @{ 'do' = 'bag'; id = $e.id; scope = 'player'; key = 'job'; value = $name }
            Send @{ 'do' = 'tell'; id = $e.id; text = "You are now a $name" }
        }
        else {
            $jobs.Remove([string]$e.id)
            Send @{ 'do' = 'bag'; id = $e.id; scope = 'player'; key = 'job'; value = '' }
            Send @{ 'do' = 'tell'; id = $e.id; text = 'Job cleared' }
        }
    }
    elseif ($e.event -eq 'bag') {
        # Another script can watch bags too ("scope":"entity" puts one on a world thing by id).
        Send @{ 'do' = 'alert'; text = "bag: player $($e.id) $($e.key) = $($e.value)" }
    }
    elseif ($e.event -eq 'leave') {
        $jobs.Remove([string]$e.id)
    }
}
