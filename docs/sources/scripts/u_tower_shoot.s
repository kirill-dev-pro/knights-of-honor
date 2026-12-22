module u_tower_shoot;

int main(CTowerUnit *self, long lFireTime, long lLookTime)
{
  long h;
  while(1) {
    h = self->FindEnemy(0);
    if (h) {
      self->AttackTarget(this, h);
      this->Sleep(lFireTime);
    } else
      this->Sleep(lLookTime);
  }
};
