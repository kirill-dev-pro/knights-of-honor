module u_catapult_shoot;

int main(CTowerUnit *self)
{
  TSLPoint ptSelf, ptTarget;
  long h;
  CUnit *pUnit;
  
	self->GetPos(&ptSelf);
  while(1) {
    h = self->FindEnemy(self->GetMaxRange());
    if (h) {
      pUnit = (CUnit *) HMO(h);
      if (pUnit) {
        pUnit->GetPos(&ptTarget);
        self->TurnAround(this, GetDirection_x_1024(&ptSelf, &ptTarget));
        self->AttackTarget(this, h);
      } else {
        self->AttackTarget(this, h);
        this->Sleep(1000);
      }
      
    } else
      this->Sleep(1000);
  }
  return 0;
};