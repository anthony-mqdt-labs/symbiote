package cache

import (
	"testing"
	"time"
)

func TestKeySameRequestSameKey(t *testing.T) {
	r := Request{User: "ana", Tool: "inbox", Version: "1", Args: "{}"}
	if Key(r) != Key(r) {
		t.Fatal("the same request gave two keys: nothing would ever be a hit")
	}
}

func TestKeyKeepsResultsApart(t *testing.T) {
	base := Request{User: "ana", Tool: "inbox", Version: "1", Args: `{"box":"all"}`}
	c := New(10, time.Minute)
	c.Set(Key(base), "ana's 3 messages")

	for name, other := range map[string]Request{
		"new tool version":  {User: "ana", Tool: "inbox", Version: "2", Args: `{"box":"all"}`},
		"other arguments":   {User: "ana", Tool: "inbox", Version: "1", Args: `{"box":"spam"}`},
		"shifted boundary":  {User: "ana", Tool: "inbox1", Version: "", Args: `{"box":"all"}`},
		"same call by ben":  {User: "ben", Tool: "inbox", Version: "1", Args: `{"box":"all"}`},
		"same call, nobody": {User: "", Tool: "inbox", Version: "1", Args: `{"box":"all"}`},
	} {
		if v, hit := c.Get(Key(other)); hit {
			t.Errorf("%s was served %q", name, v)
		}
	}
}
