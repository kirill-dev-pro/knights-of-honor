module unit_burn;

int main(CUnit *pu)
{
  //Where to go
  TSL3DPoint  ptGoto; 
  
  //How many times to run
  long        lTimes;
  
  if (!pu)
    return;
  
  lTimes = GetRangedRnd(1, 3);
  
  while (lTimes > 0 && !pu->m_nFloor) {

    //Get burning point  
    pu->GetBurninngPoint(&ptGoto, 100);
    
    //Walk 
    unit::MoveToPt(pu, &ptGoto, 0);

    //Decrement    
    lTimes--;
  }
  
  //Animate death
  pu->Animate(UI_DIEBURNING1 + GetRangedRnd(0, 2));
  
  //Destroy object
  DestroyMapObj(pu);
};