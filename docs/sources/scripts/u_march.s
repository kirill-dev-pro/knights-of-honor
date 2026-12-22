module u_march;

CSquad *psq; // defined in global scope to preserve pointer while sleeping

void main(CUnit *self)
{
  long res;
  long hEnemy;
  long lCollisions = 0;
  long lTime;
  long lLoopTime = -1000;
  psq = self->GetSquad();
  while (666) {
    lTime = GameTime();
    if (lTime - lLoopTime < 100)
      { /*breakpoint;*/ this->Sleep(101); }
    lLoopTime = lTime;
    
    hEnemy = self->GetEnemy();
    if (hEnemy) {
      res = self->MoveTowardsH(this, hEnemy, self->FightRange(hEnemy), 500, (long *) 0);
    } else {
      res = self->March(this, 500/*GetRangedRnd(500,600)*/); 
    }
    if (res == MSR_ARRIVED) {
      if (hEnemy) {
        if (0 > self->Fight(this, hEnemy))
          this->Sleep(100);
        else
          this->Sleep(50);
      } else if (psq->NearTent() && CanCamp(psq->GetType())) {
        self->Camp();
        return;
      } //else
        //this->Sleep(1002);
      lCollisions = 0;   
      continue;
    }

    if (res == MSR_COLLIDED) {
      //lCollisions = lCollisions + 1;
      //if (lCollisions > 0) {
      //  if (!self->ResolveCollision())
          this->Sleep(500); //self->Animate(this, UI_TAUNT, 100, (long*)0); //self->Taunt(this);
      //} else
      //  this->Sleep(100);    
    } else {
      lCollisions = 0;
      if (res != MSR_TIMELIMIT) {
        this->Sleep(1001);
      }
    }
  }
};
