module priest;




int main(CVillager *self, long *plBefore)
{
  TSLPoint ptWanderTarget;
  while (1)
  {
    GetVillagerWanderTarget(self, 600, &ptWanderTarget);
    unit::MoveToXY(self, ptWanderTarget.x, ptWanderTarget.y, 0);
    self->Animate("read");
  }
};