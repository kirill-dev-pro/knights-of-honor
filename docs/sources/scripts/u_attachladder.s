module u_attachladder;

CLadderMan *g_self;

void init()
{
  g_self = (CLadderMan *) 0;
};

int exit()
{
  if (g_self)
    g_self->DetachLadder();
};


int main(CLadderMan *self)
{
  long hTarget, lDir;
	TSLPoint ptToGo;

  g_self = self;
  while (666) {
    if (!self->GetTarget(&hTarget, &ptToGo, &lDir))
      { self->Breath(this, 1000, (long *) 0); continue; }
    if (MSR_ARRIVED != unit::MoveToXY(self, ptToGo.x, ptToGo.y, 0)) 
      { self->Breath(this, 1000, (long *) 0); continue; }
	  self->TurnAround(this, lDir);
	  self->AttachLadder(this);
	  return 0;
  }
  return 0;
};